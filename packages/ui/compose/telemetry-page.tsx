import { Link } from '@tanstack/react-router'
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
import { formatBytes, normalizeDashboard, normalizeUiStyle, postCommand, runningPhase } from './api'
import { copyFor, resolveLanguage } from './copy'
import { SparkAreaSvg, StructuredDataView } from './data-viz'
import { appendCpu, firstFrameDelay, type LiveSample, pulseMetrics } from './pulse-series'
import { eventTime } from './history-query'
import { ResourceReading } from './resource-reading'
import { cardSurface, TrayReleaseControl, useHost, usePulseView } from './shell'
import type { PluginQueryResult } from './types'

type Query = { command: string; capability?: string }
type Reply = { pid: number; busy: boolean; result?: PluginQueryResult; error?: string; idle?: boolean; first?: 'waiting' | 'retry' }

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

    async function query(request: Query, attempt = 0) {
      if (pending || document.hidden || stopped) return
      window.clearTimeout(timer)
      const controller = new AbortController()
      pending = controller
      settled = false
      setReply((last) => ({
        pid: instance, busy: true, result: request === automatic ? last?.result : undefined,
        first: request === automatic ? last?.first : undefined,
      }))
      const { ok, data, error } = await postCommand<PluginQueryResult>(request, controller.signal)
      if (stopped || controller.signal.aborted) return
      pending = undefined
      settled = true
      const next: Reply = { pid: instance, busy: false }
      // Discovery status has its own enabled flag, independent of the process.
      if (ok && data?.enabled === false && data.status === 'idle') next.idle = true
      else if (!ok || data?.ok !== true) next.error = error ?? data?.code ?? 'invalid_record'
      else if (id === 'strata.pulse' && data.sourcePid !== instance) next.error = 'instance_changed'
      else next.result = data
      const delay = id === 'strata.pulse' && next.result && request === automatic
        ? firstFrameDelay(next.result.sample, next.result.readings, attempt) : null
      if (delay !== null) next.first = delay ? 'waiting' : 'retry'
      setReply(next)
      if (request !== automatic || document.hidden || next.idle) return
      if (delay) {
        timer = window.setTimeout(() => void query(request, attempt + 1), delay)
      } else if (refreshMs > 0) {
        // 已到上限时只保留用户选择的刷新周期，直到收到真实帧。
        timer = window.setTimeout(() => void query(request, delay === 0 ? attempt : 0), refreshMs)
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
  }, [id, pid, automatic, refreshMs, once])

  const current = reply?.pid === pid ? reply : null
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const copy = copyFor(state.language, state.systemLocale)
  const running = pid != null && !current?.idle
  const busy = running && (current?.busy ?? !!automatic)
  const notice = !running ? (zh ? '没有运行中的插件实例' : 'No running plugin instance')
    : current?.error ? (zh ? '查询失败' : 'Query failed') + ' · ' + current.error
    : current?.first === 'waiting' ? (zh ? '正在等候首次采样…' : 'Waiting for the first sample…')
    : current?.first === 'retry' ? (zh ? '尚未收到读数，请点击刷新。' : 'No reading yet. Select Refresh to try again.')
    : busy && !current?.result ? copy.loading : null
  return {
    plugin, running, busy, notice, failed: !!current?.error, result: current?.result,
    first: current?.first,
    query: (request: Query) => send.current(request),
  }
}

const pulseQuery = { command: 'pulse-query' }

type Archive = {
  active: boolean; failed: boolean; frames: number; points: number
  commit: string | null; firstUnsavedNs: string | null
}

type SavePeriod = 60 | 300 | 1800
type HistoryBuffer = {
  revision: string
  configured: SavePeriod
  status: {
    seconds: SavePeriod
    frames: number
    points: number
    bytes: number
    since: string | null
    confirmed: string
    commit: string | null
    issue: 'none' | 'blocked' | 'metadata'
    uncertainSince: string | null
    uncertainFrames: string
    uncertainPoints: string
    missedSince: string | null
    missedFrames: string
    missedPoints: string
  }
}

type BufferReply = { ok: boolean; pid?: number; buffer?: HistoryBuffer; code?: string }

function PulseBuffer({ pulse, zh }: { pulse: ReturnType<typeof usePluginQuery>; zh: boolean }) {
  const state = useHost()
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const plugin = pulse.plugin
  const selected = state.onboarding.optedIn.includes('strata.pulse')
  const scoped = state.onboarding.scope.roots.length > 0
  const pid = pulse.running && selected && scoped && !state.protection?.locked ? plugin?.pid : null
  const [buffer, setBuffer] = useState<HistoryBuffer>()
  const [choice, setChoice] = useState<{ seconds: SavePeriod; revision: string }>()
  const [notice, setNotice] = useState<'saved' | 'changed' | 'refresh' | 'stale' | 'failed' | null>(null)
  const [busy, setBusy] = useState(false)
  const pending = useRef<AbortController | null>(null)
  const current = buffer?.status
  const staleChoice = !!choice && !!buffer && choice.revision !== buffer.revision
  const proposed = (!staleChoice && choice ? choice.seconds : current?.seconds) ?? 300
  const changed = !!buffer && (proposed !== buffer.configured || proposed !== current?.seconds)
  const t = (cn: string, en: string) => zh ? cn : en
  const duration = (seconds: SavePeriod) => seconds / 60 + t(' 分钟', ' min')
  const time = (ns: string) => eventTime(ns, zh ? 'zh-CN' : 'en')
  const issue = current && current.issue !== 'none'
  const gap = !!(current?.missedSince || current?.uncertainSince)
  const warn = staleChoice || notice === 'stale' || notice === 'failed'

  async function read(action: 'status' | 'save' | 'interval') {
    if (!pid || pending.current || document.hidden || (action === 'interval' && staleChoice)) return
    const request = new AbortController()
    pending.current = request
    setBusy(true)
    setNotice(null)
    const args = action === 'interval' ? { seconds: proposed, revision: buffer?.revision } : {}
    const { ok, data } = await postCommand<BufferReply>({
      command: 'pulse-buffer-' + action, pid, ...args,
    }, request.signal)
    if (request.signal.aborted) return
    pending.current = null
    setBusy(false)
    if (!ok || !data?.ok || data.pid !== pid || !data.buffer?.status) {
      setBuffer(undefined)
      if (data?.code === 'revision_conflict') setChoice(undefined)
      setNotice(data?.code === 'revision_conflict' ? 'stale' : 'failed')
      return
    }
    const next = data.buffer
    setBuffer(next)
    // Status reads and manual saves do not apply the interval preview.
    if (action === 'interval' && next.configured === proposed && next.status.seconds === proposed) {
      setChoice(undefined)
    }
    const complete = next.status.issue === 'none' && next.status.frames === 0
    if (action === 'interval') {
      setNotice(next.configured === proposed && next.status.seconds === proposed ? 'changed' : 'failed')
    } else if (action === 'save') {
      setNotice(complete && !next.status.uncertainSince && !next.status.missedSince ? 'saved' : null)
    } else {
      setNotice('refresh')
    }
  }

  useEffect(() => {
    function cancel() {
      pending.current?.abort()
      pending.current = null
    }
    function visible() {
      if (document.hidden) {
        cancel()
        setBuffer(undefined)
        setBusy(false)
      } else {
        void read('status')
      }
    }
    visible()
    document.addEventListener('visibilitychange', visible)
    return () => {
      document.removeEventListener('visibilitychange', visible)
      cancel()
    }
  }, [pid])

  const badge = issue ? t('保存受阻', 'Save blocked') : gap ? t('有缺口', 'Gaps')
    : current?.frames ? t('待保存', 'Pending') : current?.commit ? t('已保存', 'Saved')
      : t('等待实测', 'Waiting for samples')
  return (
    <Card className={card.className} data-kind={card.kind} data-tray-hold={!!choice || changed || busy}>
      <CardContent className='flex min-w-0 flex-col gap-3 text-sm'>
        <div className='flex flex-wrap items-center justify-between gap-2'>
          <div className='flex flex-wrap items-center gap-2'>
            <h2 className='font-semibold'>{t('性能历史保存', 'Performance history saving')}</h2>
            {current && <Badge variant={issue || gap ? 'destructive' : 'secondary'}>{badge}</Badge>}
          </div>
          <Button type='button' variant='outline' size='sm' asChild>
            <Link to='/history/pulse'>{t('查看性能历史', 'View performance history')}</Link>
          </Button>
        </div>
        {!pid ? (
          <p className='text-muted-foreground'>
            {!scoped ? <Link className='underline' to='/settings'>{t('先设置监视范围', 'Set a monitoring scope first')}</Link>
              : !selected || !plugin?.enabled ? <Link className='underline' to='/plugins'>{t('在插件市场启用性能采集', 'Enable Pulse in Plugins')}</Link>
                : <Link className='underline' to='/service'>{t('开启实时监视后可设置保存周期', 'Start live monitoring to change the save interval')}</Link>}
          </p>
        ) : (
          <>
            {current && (
              <>
                <div className='grid min-w-0 gap-2 sm:grid-cols-2'>
                  <div>
                    <p className='text-xs text-muted-foreground'>{t('最近一次查询时待保存', 'Pending at last check')}</p>
                    <p className='ws-num'>{current.frames} {t('帧', 'frames')} · {current.points} {t('个实测点', 'points')} · {formatBytes(current.bytes)}</p>
                    {current.since && <p className='text-xs break-words'>{t('最早', 'Oldest')} {time(current.since)}</p>}
                  </div>
                  <div>
                    <p className='text-xs text-muted-foreground'>{t('本次采集已确认保存', 'Confirmed in this session')}</p>
                    <p className='ws-num'>{current.confirmed} {t('帧', 'frames')}{current.commit && <> · {t('提交', 'Commit')} {current.commit}</>}</p>
                    <p className='text-xs'>{t('当前周期', 'Active interval')} {duration(current.seconds)}
                      {buffer && buffer.configured !== current.seconds && <> · {t('重开后', 'On restart')} {duration(buffer.configured)}</>}</p>
                  </div>
                </div>
                <div role='group' aria-label={t('保存周期', 'Save interval')} className='flex flex-wrap gap-2'>
                  {([60, 300, 1800] as const).map(seconds => (
                    <Button key={seconds} type='button' size='sm' disabled={busy} aria-pressed={seconds === proposed}
                      variant={seconds === proposed ? 'default' : 'outline'}
                      onClick={() => {
                        if (!buffer) return
                        setChoice(seconds === current.seconds && seconds === buffer.configured
                          ? undefined : { seconds, revision: buffer.revision })
                        setNotice(null)
                      }}>
                      {duration(seconds)}{seconds === 300 && t('（默认）', ' (default)')}
                    </Button>
                  ))}
                  <Button type='button' variant='outline' size='sm' disabled={!changed || busy || staleChoice}
                    onClick={() => void read('interval')}>{t('应用周期', 'Apply interval')}</Button>
                </div>
                <p className='text-xs text-muted-foreground'>
                  {zh ? '保留实测时间和原始精度。最早一帧等待 ' + duration(proposed) + ' 后保存，缓冲先满会提前保存。突然断电可能丢失这段未提交的数据，写入故障时可能更久。切换周期先保存待存帧。'
                    : 'Original times and precision are retained. Save ' + duration(proposed) + ' after the first frame, or sooner when full. A power loss can lose this interval or more if storage fails. Applying a different interval saves pending frames first.'}
                </p>
                {(issue || gap) && <Alert variant='destructive' role='alert'>
                  <AlertDescription>
                    {current.issue === 'metadata' && <p>{t('实测点已提交，峰值或计数未能更新。重试不会重复写入这些点。', 'Points are committed. A peak or count update failed. Retrying will not duplicate those points.')}</p>}
                    {current.issue === 'blocked' && <p>{t('自动保存已暂停。请检查磁盘空间和权限，再点“立即保存”。', 'Automatic saving paused. Check disk space and permissions, then select Save now.')}</p>}
                    {current.missedSince && <p>{t('未能排队', 'Could not queue')} {current.missedFrames} {t('帧', 'frames')} · {current.missedPoints} {t('点，始于', 'points since')} {time(current.missedSince)}</p>}
                    {current.uncertainSince && <p>{t('提交结果未知，未重发', 'Unconfirmed and not replayed')} {current.uncertainFrames} {t('帧', 'frames')} · {current.uncertainPoints} {t('点，始于', 'points since')} {time(current.uncertainSince)}</p>}
                    <Link to='/settings' className='underline'>{t('打开设置', 'Open settings')}</Link>
                  </AlertDescription>
                </Alert>}
              </>
            )}
            <div className='flex flex-wrap items-center gap-2'>
              <Button type='button' size='sm' disabled={busy || !current} onClick={() => void read('save')}>{t('立即保存', 'Save now')}</Button>
              <Button type='button' size='sm' variant='outline' disabled={busy} onClick={() => void read('status')}>{t('刷新状态', 'Refresh status')}</Button>
              <span role={warn ? 'alert' : 'status'} className={warn ? 'text-destructive' : 'text-muted-foreground'}>
                {busy ? t('正在核对…', 'Checking…')
                  : staleChoice ? t('保存周期已在其他窗口更新，请重新选择。', 'The saved interval changed. Choose again.')
                  : notice === 'stale' ? t('周期已被更改，请刷新后重新选择。', 'Interval changed. Refresh before choosing again.')
                    : notice === 'failed' ? t('未能确认结果。请刷新并检查存储位置。', 'Result unconfirmed. Refresh and check storage.')
                      : notice === 'saved' ? t('待存帧已提交', 'Pending frames committed')
                        : notice === 'changed' ? t('保存周期已更新', 'Interval updated')
                          : notice === 'refresh' ? t('已更新状态', 'Status updated') : null}
              </span>
            </div>
          </>
        )}
      </CardContent>
    </Card>
  )
}

function PulseArchive({ pulse, zh }: { pulse: ReturnType<typeof usePluginQuery>; zh: boolean }) {
  const state = useHost()
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState(false)
  const status = pulse.result?.archive as Archive | null | undefined
  const active = !!status?.active
  const pid = pulse.plugin?.pid
  const selected = state.onboarding.optedIn.includes('strata.pulse')
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const link = <Button type='button' variant='outline' size='sm' asChild>
    <Link to='/history/pulse'>{zh ? '查看性能历史' : 'View performance history'}</Link>
  </Button>
  async function change() {
    if (saving || !pid || !pulse.running) return
    setSaving(true)
    setError(false)
    const enabled = !active
    const { ok, data } = await postCommand<{ ok: boolean; archive?: Archive }>({
      command: 'pulse-archive-v1', pid, enabled,
    })
    setError(!ok || !data?.ok || data.archive?.active !== enabled)
    setSaving(false)
    pulse.query(pulseQuery)
  }

  if (!state.protection?.encrypted) {
    const identity = JSON.stringify([state.user, state.selectedRoot, state.protection, state.onboarding.scope, selected, pulse.running, pid])
    return <PulseBuffer key={identity} pulse={pulse} zh={zh} />
  }
  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardContent className='flex flex-col gap-2'>
        <div className='flex flex-wrap items-center justify-between gap-2'>
          <div className='flex flex-wrap items-center gap-2'>
            <h2 className='font-semibold'>{zh ? '加密保存性能读数' : 'Encrypted performance history'}</h2>
            {active && <Badge>{zh ? '本次会话已开启' : 'On for this session'}</Badge>}
          </div>
          <div className='flex flex-wrap gap-2'>
            {state.protection.locked ? (
              <Button size='sm' asChild><Link to='/settings'>{zh ? '前往解锁' : 'Unlock in Settings'}</Link></Button>
            ) : !selected ? (
              <Button size='sm' asChild><Link to='/plugins'>{zh ? '启用 Pulse' : 'Enable Pulse'}</Link></Button>
            ) : !pulse.running ? (
              <Button size='sm' asChild><Link to='/service'>{zh ? '前往实时监控' : 'Start or resume monitoring'}</Link></Button>
            ) : (
              <Button type='button' size='sm' disabled={saving || pulse.busy || !pid || pulse.failed || !pulse.result}
                onClick={() => void change()}>
                {saving ? (zh ? '正在更新…' : 'Updating…') : active
                  ? (zh ? '停止保存' : 'Stop saving') : (zh ? '本次开始保存' : 'Save for this session')}
              </Button>
            )}
            {link}
          </div>
        </div>
        <p className='text-xs text-muted-foreground'>
          {zh ? '只保存开启后的实测值，不含进程明细和缓存温度。暂停监控、锁定或退出后需重新开启。旧明文文件保持原样。'
            : 'Save new measurements only. Process details and cached temperatures stay out. Turn saving on again after pausing monitoring, locking or exiting. Existing plaintext files stay unchanged.'}
        </p>
        {status?.commit && <p className='text-sm ws-num' role='status'>
          {zh ? '已保存' : 'Saved'} {status.frames} {zh ? '帧' : 'frames'} · {status.points} {zh ? '个实测点' : 'measurements'} · {zh ? '提交' : 'Commit'} {status.commit}
        </p>}
        {status?.firstUnsavedNs && <p role='alert' className='text-sm break-all'>
          {zh ? '首次未能确认保存的时间' : 'First unconfirmed save'} {eventTime(status.firstUnsavedNs, zh ? 'zh-CN' : 'en')}{' '}
          <Link className='underline' to='/history'>{zh ? '查看采集缺口' : 'Review collection gaps'}</Link>
        </p>}
        {error && <Alert variant='destructive'><AlertDescription role='alert'>
          {zh ? '无法确认保存状态。请刷新读数，检查保险库、插件版本和权限后再试。' : 'Unable to confirm saving. Refresh readings and check vault access, plugin version and permissions before retrying.'}
        </AlertDescription></Alert>}
      </CardContent>
    </Card>
  )
}

export type Reading = {
  id: string
  status: string
  unit: string
  source: string
  value?: number
  reason?: string
  observedAtMs?: number
}

export function measuredNumber(readings: Reading[], id: string): number | null {
  const found = readings.find((r) => r?.id === id)
  if (!found || found.status !== 'measured' || typeof found.value !== 'number' || !Number.isFinite(found.value)) {
    return null
  }
  return found.value
}

// 两个页面只用这一份查询与曲线。每次查询同时读取保存进度，不把实时曲线送回历史。
export function useLivePulse() {
  const pulse = usePluginQuery('strata.pulse', pulseQuery)
  const view = usePulseView()
  const readings = Array.isArray(pulse.result?.readings) ? pulse.result.readings as Reading[] : []
  const sample = (pulse.result?.sample ?? undefined) as LiveSample | undefined
  const pid = pulse.running ? pulse.plugin?.pid : null
  const ppm = measuredNumber(readings, 'cpu.usage.ppm')
  const cpuPct = ppm !== null ? Number((ppm / 10000).toFixed(1)) : null
  const [trend, setTrend] = useState(view.trend)
  useEffect(() => {
    if (pid == null || pulse.failed || document.hidden || (pulse.result && cpuPct === null)) {
      view.trend = undefined
    } else if (cpuPct !== null) {
      view.trend = appendCpu(view.trend, pid, sample, cpuPct)
    } else {
      return
    }
    setTrend(view.trend)
  }, [view, sample, cpuPct, pid, pulse.failed, pulse.result])
  const cpuHistory = cpuPct !== null && trend && trend.pid === pid && trend === view.trend ? trend.points : []
  return { pulse, readings, cpuPct, cpuHistory, sample }
}

export function temperatureReading(item: Reading | undefined, zh: boolean) {
  if (item?.unit !== 'millic' || typeof item.value !== 'number' || !Number.isFinite(item.value)) return null
  const celsius = item.value / 1000
  if (item.status === 'measured') return { celsius, cachedAt: null }
  if (item.status !== 'cached' || typeof item.observedAtMs !== 'number' ||
    !Number.isSafeInteger(item.observedAtMs) || item.observedAtMs < 0) return null
  const time = new Date(item.observedAtMs).toLocaleTimeString(zh ? 'zh-CN' : 'en-GB', { hour12: false })
  return { celsius, cachedAt: (zh ? '上次测量 ' : 'Last read ') + time }
}

function displayReading(item: Reading | undefined, zh: boolean, unavailable: string) {
  if (!item) return unavailable
  const { value, unit, status, reason } = item
  if (status === 'baseline') return zh ? '正在采集基线' : 'Collecting baseline'
  const temperature = temperatureReading(item, zh)
  if (temperature) {
    const { celsius, cachedAt } = temperature
    return celsius.toFixed(1) + ' °C' + (cachedAt ? ' · ' + cachedAt : '')
  }
  if (status !== 'measured' || typeof value !== 'number' || !Number.isFinite(value)) {
    const message = status === 'unsupported' ? (zh ? '不支持' : 'Unsupported')
      : status === 'failed' ? (zh ? '采集失败' : 'Failed') : unavailable
    return reason ? message + ' · ' + reason : message
  }
  if (unit === 'ppm') return (value / 10000).toFixed(1) + '%'
  if (unit === 'bytes') return formatBytes(value)
  return value + ' ' + unit
}

export function TelemetryPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const { pulse, readings, cpuPct, cpuHistory, sample } = useLivePulse()
  const healthQuery = usePluginQuery('strata.health')
  const budgetQuery = usePluginQuery('strata.budget')
  const health = healthQuery.result
  const budget = budgetQuery.result
  const measured = pulseMetrics.filter(([id]) => measuredNumber(readings, id) !== null).length
  const history = pulse.running && !pulse.failed ? pulse.result?.history : undefined
  const saveProblem = history === 'failed' || history === 'gap' || history === 'unknown' || history === 'halted'
  const historyText = history === 'live_only'
    ? (zh ? '保险库已启用。Pulse 只显示实时读数，不保存新的性能历史。已有文件保持不变。' : 'The vault is enabled. Pulse shows live readings only. No new performance history is saved. Existing files are unchanged.')
    : history === 'halted'
      ? (zh ? '加密保存已停止，部分读数可能未保存。检查存储位置和可用空间后，点击“本次开始保存”重试。' : 'Encrypted saving stopped. Some readings may be missing. Check the storage location and free space, then select Save for this session to retry.')
      : history === 'failed'
        ? state.protection?.encrypted
          ? (zh ? '性能历史未完整保存。请检查存储位置和可用空间。下批会自动重试。' : 'Some performance history could not be saved. Check the storage location and free space. Pulse will try again with the next batch.')
          : (zh ? '性能历史未完整保存。检查空间和权限后，在下方刷新状态并立即保存。' : 'Performance history is incomplete. Check space and permissions, then refresh the status and select Save now.')
        : history === 'gap'
          ? (zh ? '已恢复保存。本次采集中有部分历史缺失。' : 'Saving has resumed. Some history from this session is missing.')
          : history === 'unknown'
            ? (zh ? '无法确认是否保存了性能历史。请刷新或检查插件版本。' : 'History status is unavailable. Refresh or check the plugin version.')
            : null

  const startup = state.startup
  const startupScale = (kib?: number | null) => Math.min(100, (kib ?? 0) * 1024 / 350_000_000 * 100) + '%'
  const duration = (us: number | null) => us == null ? '—' : (us / 1000).toFixed(2) + ' ms'
  const memory = (kib: number | null) => kib == null ? '—' : formatBytes(kib * 1024)

  return (
    <section className='flex flex-col gap-3'>
      <div className='ws-page-head glass ws-card-glass' data-kind={cardKind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>{copy.telemetryTitle}</h1>
            <Badge variant={pulse.running ? 'default' : 'secondary'}>Pulse: {pulse.plugin?.phase ?? 'stopped'}</Badge>
            {history === 'saved' ? <Badge variant='secondary'>{zh ? '最近一批已保存' : 'Last batch saved'}</Badge> : null}
            {history === 'pending' ? <Badge variant='secondary'>{zh ? '等待首批读数' : 'Waiting for first batch'}</Badge> : null}
            <Badge variant={healthQuery.running ? 'default' : 'secondary'}>Health: {healthQuery.plugin?.phase ?? 'stopped'}</Badge>
            <Badge variant={budgetQuery.running ? 'default' : 'secondary'}>Budget: {budgetQuery.plugin?.phase ?? 'stopped'}</Badge>
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>{copy.telemetryBody}</p>
        </div>
        <div className='flex flex-wrap items-center gap-1.5 min-w-0'>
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

      {historyText ? <Alert variant={saveProblem ? 'destructive' : 'default'} role={saveProblem ? 'alert' : 'status'}>
        <AlertDescription>
          {historyText}
          {history === 'failed' || history === 'halted' ? <Link to='/settings' className='underline'>{zh ? '打开设置' : 'Open settings'}</Link> : null}
        </AlertDescription>
      </Alert> : null}

      <PulseArchive key={pulse.running ? pulse.plugin?.pid : 'idle'} pulse={pulse} zh={zh} />
      <ResourceReading zh={zh} />
      <div className='ws-grid-telem'>
        <Card className='glass ws-card-glass py-4 gap-2 items-center text-center' data-kind={cardKind}>
          <CardHeader className='pb-0 w-full flex flex-col items-center'>
            <CardTitle className='text-sm'>{zh ? '本次实测' : 'Measured now'}</CardTitle>
          </CardHeader>
          <CardContent className='flex flex-col items-center gap-2'>
            <div className='ws-pulse-ring'>
              <div className='text-center'>
                <div className='ws-num text-2xl font-extrabold'>
                  {readings.length ? measured + ' / ' + pulseMetrics.length : '—'}
                </div>
                <div className='text-[10px] text-muted-foreground'>
                  {zh ? '实时指标' : 'Live metrics'}
                </div>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader className='pb-1'>
            <div className='flex flex-wrap items-center justify-between gap-2'>
              <CardTitle className='text-sm'>{zh ? '实时 CPU 使用率' : 'Live CPU usage'}</CardTitle>
              <Badge variant='secondary' className='ws-num'>{cpuPct === null ? '—' : cpuPct.toFixed(1) + '%'}</Badge>
            </div>
            <CardDescription className='text-xs'>
              {!pulse.running ? copy.telemetryIdleHint : sample
                ? (zh ? '最多显示 24 次实测，重复刷新不加点。' : 'Up to 24 samples. Refreshing the same sample adds no point.')
                : readings.length ? (zh ? '旧版采集器，按最近 24 次刷新显示。' : 'Legacy collector. Showing up to 24 refreshes.')
                  : pulse.first ? pulse.notice : copy.unobserved}
              {sample ? (
                <span className='block ws-num'>
                  {zh ? '采样' : 'Sample'} #{sample.sequence} · {eventTime(sample.sampledNs, zh ? 'zh-CN' : 'en')}
                </span>
              ) : null}
            </CardDescription>
          </CardHeader>
          <CardContent>
            {cpuHistory.length >= 2 ? (
              <SparkAreaSvg points={cpuHistory} gradId='ws-telem-cpu' height={84} live />
            ) : (
              <p role='status' className='text-xs text-muted-foreground'>
                {cpuPct !== null ? (zh ? '等待下一次采样' : 'Waiting for the next sample') : copy.unobserved}
              </p>
            )}
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader className='pb-1'>
            <CardTitle className='text-sm'>{zh ? '启动时内存' : 'Memory at startup'}</CardTitle>
            <CardDescription>{zh ? '按 350 MB 标尺显示' : 'Shown on a 350 MB scale'}</CardDescription>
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
                    width: startupScale(startup?.rssKiB),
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
                    width: startupScale(startup?.treeRssKiB),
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
            <Table className='table-fixed'>
              <TableHeader>
                <TableRow>
                  <TableHead className='whitespace-normal wrap-anywhere'>{copy.telemetryKey}</TableHead>
                  <TableHead className='whitespace-normal wrap-anywhere'>{copy.telemetryValue}</TableHead>
                  <TableHead className='whitespace-normal wrap-anywhere'>{zh ? '数据来源' : 'Source'}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {pulseMetrics.map(([id, en, cn]) => {
                  const item = readings.find((reading) => reading?.id === id)
                  return (
                    <TableRow key={id}>
                      <TableCell className='whitespace-normal wrap-anywhere'>{zh ? cn : en}</TableCell>
                      <TableCell className='ws-num whitespace-normal wrap-anywhere'>{displayReading(item, zh, copy.unobserved)}</TableCell>
                      <TableCell className='ws-mono text-xs whitespace-normal wrap-anywhere'>{item?.source ?? '—'}</TableCell>
                    </TableRow>
                  )
                })}
              </TableBody>
            </Table>
          ) : pulse.result && !pulse.first ? <p role='status'>{copy.unobserved}</p> : null}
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
              <Table className='table-fixed'>
                <TableHeader>
                  <TableRow>
                    <TableHead className='whitespace-normal wrap-anywhere'>{copy.telemetryKey}</TableHead>
                    <TableHead className='whitespace-normal wrap-anywhere'>{copy.telemetryValue}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {Object.entries(health.fields).map(([key, value]) => (
                    <TableRow key={key}>
                      <TableCell className='ws-mono text-xs whitespace-normal wrap-anywhere'>{key}</TableCell>
                      <TableCell className='ws-mono text-xs whitespace-normal wrap-anywhere'>{value}</TableCell>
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
              <Table className='table-fixed'>
                <TableHeader>
                  <TableRow>
                    <TableHead className='whitespace-normal wrap-anywhere'>{copy.telemetryKey}</TableHead>
                    <TableHead className='whitespace-normal wrap-anywhere'>{copy.telemetryValue}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {Object.entries(budget.fields).map(([key, value]) => (
                    <TableRow key={key}>
                      <TableCell className='ws-mono text-xs whitespace-normal wrap-anywhere'>{key}</TableCell>
                      <TableCell className='ws-mono text-xs whitespace-normal wrap-anywhere'>{value}</TableCell>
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

type UsageRow = {
  pid: number
  host: boolean
  plugin: string | null
  cores: number | null
  cpuUs: number | null
  rssKiB: number | null
  readBytes: number | null
  writeBytes: number | null
  writeBps: number | null
}

type UsageSnapshot = { gaps: number | null; rows: UsageRow[]; shared: string[] }
type UsageMetric = 'cores' | 'rssKiB' | 'writeBps'

// The page owns this timer. Never add a process walk to the global state poll.
function useSelfUsage(locked: boolean, refreshMs: number, paused: boolean) {
  const [sample, setSample] = useState<UsageSnapshot | null>(null)
  const [failed, setFailed] = useState(false)
  const [busy, setBusy] = useState(false)
  const refresh = useRef(() => {})

  useEffect(() => {
    setBusy(false)
    if (locked) {
      setSample(null)
      setFailed(false)
      return
    }
    let timer: number | undefined
    let pending: AbortController | undefined
    const stop = () => {
      window.clearTimeout(timer)
      pending?.abort()
      pending = undefined
    }
    async function read() {
      if (document.hidden || pending) return
      window.clearTimeout(timer)
      const controller = new AbortController()
      pending = controller
      setBusy(true)
      const { ok, data } = await postCommand<UsageSnapshot>({ command: 'self-usage' }, controller.signal)
      if (controller.signal.aborted) return
      pending = undefined
      const valid = ok && Array.isArray(data?.rows) && data.rows.length > 0 && Array.isArray(data.shared)
      setSample(valid ? data : null)
      setFailed(!valid)
      setBusy(false)
      if (!paused && refreshMs) timer = window.setTimeout(read, refreshMs)
    }
    refresh.current = read
    const visibility = () => {
      if (document.hidden) {
        stop()
        setBusy(false)
      } else if (!paused) void read()
    }
    visibility()
    document.addEventListener('visibilitychange', visibility)
    return () => {
      document.removeEventListener('visibilitychange', visibility)
      stop()
      refresh.current = () => {}
    }
  }, [locked, refreshMs, paused])

  return { sample, failed, busy, refresh: () => refresh.current() }
}

export function SelfUsagePage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const locked = !!state.protection?.locked
  const { refreshMs } = normalizeDashboard(state.dashboard)
  const [paused, setPaused] = useState(false)
  const [sort, setSort] = useState<UsageMetric>('writeBps')
  const { sample, failed, busy, refresh } = useSelfUsage(locked, refreshMs, paused)
  const rows = [...(sample?.rows ?? [])].sort((a, b) =>
    (b[sort] ?? -1) - (a[sort] ?? -1) || (b.writeBytes ?? -1) - (a.writeBytes ?? -1) || a.pid - b.pid)
  const decimal = (value: number | null, scale = 1, digits = 3) =>
    value == null ? '—' : (value * scale).toFixed(digits)
  const total = (key: UsageMetric) =>
    sample?.gaps === 0 && rows.every(row => row[key] != null)
      ? rows.reduce((sum, row) => sum + row[key]!, 0)
      : null
  const metrics = [
    ['cores', zh ? 'CPU 逻辑核' : 'CPU cores', decimal(total('cores'), 1, 4)],
    ['rssKiB', zh ? '常驻内存合计' : 'Summed RSS', decimal(total('rssKiB'), 1024 / 1e6, 2) + ' MB'],
    ['writeBps', zh ? '逻辑写入速度' : 'Logical write rate', decimal(total('writeBps'), 1e-6, 4) + ' MB/s'],
  ] as const
  const compression = state.compression

  return (
    <section className='flex flex-col gap-3 min-w-0'>
      <div className='ws-page-head glass ws-card-glass' data-kind={card.kind}>
        <div className='min-w-0'>
          <h1 className='text-lg font-bold tracking-tight'>{copy.selfUsage}</h1>
          <p className='text-xs text-muted-foreground mt-0.5'>
            {zh ? '桌面程序及其子进程，独立服务除外。仅查看时采样。' : 'Desktop and its children, excluding separate services. Samples only while open.'}
          </p>
        </div>
        <div className='flex flex-wrap items-center gap-2'>
          <Button size='sm' variant='outline' asChild><Link to='/settings'>{copy.settings}</Link></Button>
          {!locked && refreshMs > 0 && (
            <Button size='sm' variant='outline' onClick={() => setPaused(!paused)}>
              {paused ? (zh ? '恢复刷新' : 'Resume updates') : (zh ? '暂停刷新' : 'Pause updates')}
            </Button>
          )}
          {!locked && <Button size='sm' onClick={refresh} disabled={busy}>{copy.refresh}</Button>}
        </div>
      </div>
      <TrayReleaseControl showSettingsLink />
      {locked ? (
        <Alert><AlertDescription><Link to='/settings' className='underline'>{copy.unlockFirst}</Link></AlertDescription></Alert>
      ) : failed ? (
        <Alert variant='destructive'><AlertDescription role='alert'>
          {zh ? '暂时无法读取进程，请点“刷新”重试。' : 'Processes unavailable. Select Refresh to retry.'}
        </AlertDescription></Alert>
      ) : !sample ? <p role='status'>{copy.loading}</p> : (
        <>
          <div className='grid grid-cols-1 gap-3 md:grid-cols-3'>
            {metrics.map(([key, label, value]) => (
              <Card key={key} className={card.className} data-kind={card.kind}>
                <CardHeader className='pb-0'><CardDescription>{label}</CardDescription></CardHeader>
                <CardContent className='ws-num text-2xl font-extrabold'>{value}</CardContent>
              </Card>
            ))}
          </div>
          {sample.gaps !== 0 && (
            <Alert><AlertDescription>
              {zh ? '部分进程不可读，合计暂缺。缺口数 ' : 'Incomplete process tree. Totals unavailable. Gaps '}{sample.gaps ?? '—'}
            </AlertDescription></Alert>
          )}
          <Card className={card.className + ' min-w-0'} data-kind={card.kind}>
            <CardHeader>
              <CardTitle className='text-base'>{zh ? '按进程查看' : 'By process'} · {rows.length}</CardTitle>
              <CardDescription>
                {zh ? 'CPU 秒数、读写量从各进程启动时累计。— 表示数据缺失或等待下一次刷新。'
                  : 'CPU seconds and I/O accumulate since each process started. A dash means missing data or a pending second sample.'}
              </CardDescription>
              <div className='flex flex-wrap items-center gap-2'>
                <span className='text-xs text-muted-foreground'>{zh ? '从高到低' : 'Highest first'}</span>
                {metrics.map(([key, label]) => (
                  <Button key={key} size='sm' variant={sort === key ? 'default' : 'outline'}
                    aria-pressed={sort === key} onClick={() => setSort(key)}>{label}</Button>
                ))}
              </div>
            </CardHeader>
            <CardContent>
              <Table>
                <TableHeader><TableRow>
                  <TableHead>{zh ? '进程' : 'Process'}</TableHead>
                  <TableHead>PID</TableHead>
                  <TableHead className='text-right'>{zh ? '逻辑核' : 'Cores'}</TableHead>
                  <TableHead className='text-right'>CPU s</TableHead>
                  <TableHead className='text-right'>RSS MB</TableHead>
                  <TableHead className='text-right'>{zh ? '读 MB' : 'Read MB'}</TableHead>
                  <TableHead className='text-right'>{zh ? '写 MB' : 'Write MB'}</TableHead>
                  <TableHead className='text-right'>{zh ? '写 MB/s' : 'Write MB/s'}</TableHead>
                </TableRow></TableHeader>
                <TableBody>
                  {rows.map(row => (
                    <TableRow key={row.pid}>
                      <TableCell>{row.host ? 'WinStrata' : row.plugin ?? (zh ? '其他子进程' : 'Other child')}</TableCell>
                      <TableCell className='ws-num'>{row.pid}</TableCell>
                      <TableCell className='ws-num text-right'>{decimal(row.cores, 1, 4)}</TableCell>
                      <TableCell className='ws-num text-right'>{decimal(row.cpuUs, 1e-6)}</TableCell>
                      <TableCell className='ws-num text-right'>{decimal(row.rssKiB, 1024 / 1e6, 2)}</TableCell>
                      <TableCell className='ws-num text-right'>{decimal(row.readBytes, 1e-6)}</TableCell>
                      <TableCell className='ws-num text-right'>{decimal(row.writeBytes, 1e-6)}</TableCell>
                      <TableCell className='ws-num text-right'>{decimal(row.writeBps, 1e-6, 4)}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
              <div className='flex flex-col gap-1 text-xs text-muted-foreground mt-3'>
                {sample.shared.length > 0 && <p>{zh ? '计入宿主的插件 · ' : 'Included in host · '}{sample.shared.join(' · ')}</p>}
                <p>{zh ? '1 核表示占满一个逻辑核心。共享内存可能重复计算。逻辑写入含管道等通信，不能据此推算 SSD 磨损。'
                  : '1 core means one fully occupied logical CPU. RSS can count shared pages twice. Logical writes include pipes and cannot measure SSD wear.'}</p>
                {compression && <p>{zh ? '记录压缩前后' : 'Records before and after compression'} · {formatBytes(compression.raw_bytes)} → {formatBytes(compression.stored_bytes)} · {zh ? '节省' : 'Saved'} {formatBytes(compression.saved_bytes)}</p>}
              </div>
            </CardContent>
          </Card>
        </>
      )}
    </section>
  )
}
