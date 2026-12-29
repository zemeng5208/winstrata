import { Link } from '@tanstack/react-router'
import { ArrowLeft, ArrowRight, History, RefreshCw, Search } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Alert, AlertDescription } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card, CardContent, CardDescription, CardHeader, CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { Label } from '../vendor/shadcn-admin/src/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '../vendor/shadcn-admin/src/components/ui/select'
import {
  Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { normalizeUiStyle, postCommand, runningPhase } from './api'
import { copyFor, resolveLanguage } from './copy'
import { blank, eventTime, openRequest } from './history-query'
import type { Detail, Edges, EventPage, ObjectPage, PulsePage, Step } from './history-query'
import { PinPreviewDialog } from './pin-preview-dialog'
import { pulseSeries, pulseUnit, pulseValue } from './pulse-series'
import { cardSurface, useHost, useRefreshState } from './shell'

type Reply<T> = { ok: true; result: T } | { ok: false; code: string }
type Session = { snapshot?: string; version: number; busy: boolean; expiry?: number }

function release(session: Session) {
  window.clearTimeout(session.expiry)
  session.version++
  session.busy = false
  const snapshot = session.snapshot
  session.snapshot = undefined
  if (snapshot) void postCommand({ command: 'history-v1', request: { action: 'close', snapshot } })
}

function message(code: string, zh: boolean) {
  switch (code) {
    case 'range': return zh ? '请选择有效的本地时间，结束时间应等于或晚于开始时间。' : 'Choose valid local times. The end must be at or after the start.'
    case 'length': return zh ? '请缩短关键词（最多 128 字节）、类型或来源（各 256 字节），并删除控制字符。' : 'Shorten the search (128 bytes), type or source (256 bytes each) and remove control characters.'
    case 'locked': return zh ? '请先在设置中解锁保险库。' : 'Unlock the vault in Settings first.'
    case 'permission_denied': return zh ? '当前范围不能读取这条记录。请在设置中检查采集范围。' : 'This record is outside the current scope. Check collection settings.'
    case 'expired': return zh ? '查询已过期或工作区已变更。请重新检索。' : 'The search expired or the workspace changed. Search again to continue.'
    case 'missing': return zh ? '找不到这条记录。请重新检索现有记录。' : 'This record is no longer available. Search again to see retained records.'
    case 'busy': return zh ? '工作区正在写入，请稍后重试。' : 'A write is in progress. Try again shortly.'
    default: return zh ? '读取失败。请检查工作区和存储位置，然后重试。' : 'Unable to read history. Check the workspace and storage location, then retry.'
  }
}

export function HistoryPage({ pulse = false }: { pulse?: boolean } = {}) {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const ready = state.storage === 'ready' && state.protection?.locked === false
  const plugin = pulse ? state.plugins.find((item) => item.id === 'strata.pulse') : undefined
  const livePid = pulse && ready && !state.protection?.encrypted && !state.paused && state.run === 'live' &&
    state.onboarding.optedIn.includes('strata.pulse') && state.onboarding.scope.roots.length > 0 &&
    runningPhase(plugin) === 'running' ? plugin?.pid ?? undefined : undefined
  // 授权、目录或运行模式变化会卸载旧视图，同时清除结果、查询词和未完成的请求。
  const identity = JSON.stringify([state.user, state.selectedRoot, state.onboarding.scope,
    state.run, state.protection?.encrypted, state.protection?.autoLockSecs, livePid])
  return (
    <section className='flex flex-col gap-3 min-w-0'>
      <div className='ws-page-head glass ws-card-glass' data-kind={card.kind}>
        <div className='min-w-0'>
          <h1 className='text-lg font-bold tracking-tight'>{pulse ? (zh ? '性能历史' : 'Performance history') : (zh ? '历史检索' : 'Saved history')}</h1>
          <p className='text-xs text-muted-foreground mt-0.5'>
            {pulse ? (zh ? '按本地时间查看 Pulse 实测值与检索时的保存状态。' : 'Browse Pulse measurements in local time and see their save status at search time.') :
              zh ? '查看本地已保存的对象、事件与采集缺口。检索不会切换采集模式。' : 'Explore saved objects, events and gaps on this device. Monitoring continues in its current mode.'}
          </p>
        </div>
        <Button size='sm' variant='outline' asChild><Link to='/settings'>{copy.settings}</Link></Button>
      </div>
      <div className='flex flex-wrap items-center gap-2'>
        <Button size='sm' variant={pulse ? 'outline' : 'default'} asChild>
          <Link to='/history' activeOptions={{ exact: true }}>{zh ? '对象与事件' : 'Objects and events'}</Link>
        </Button>
        <Button size='sm' variant={pulse ? 'default' : 'outline'} asChild>
          <Link to='/history/pulse'>{zh ? '性能读数' : 'Performance readings'}</Link>
        </Button>
        <Button size='sm' variant='outline' asChild>
          <Link to='/history/apps'>{copy.appArchiveNav}</Link>
        </Button>
        {pulse && <Link to='/telemetry' className='text-sm underline'>{zh ? '采样与保存' : 'Sampling and saving'}</Link>}
      </div>
      {ready ? <HistoryBrowser key={identity + String(pulse)} zh={zh} pulse={pulse} livePid={livePid} /> : (
        <Alert><AlertDescription><Link to='/settings' className='underline'>
          {state.protection?.locked ? copy.unlockFirst : zh ? '请在设置中选择可用的存储目录。' : 'Select an available storage folder in Settings.'}
        </Link></AlertDescription></Alert>
      )}
    </section>
  )
}

function HistoryBrowser({ zh, pulse, livePid }: { zh: boolean; pulse: boolean; livePid?: number }) {
  const [includePending, setIncludePending] = useState(true)
  const pendingPid = includePending ? livePid : undefined
  const state = useHost()
  const refresh = useRefreshState()
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const [filters, setFilters] = useState(blank)
  const [page, setPage] = useState<ObjectPage>()
  const [series, setSeries] = useState('memory.used.bytes')
  const [metrics, setMetrics] = useState<PulsePage>()
  const [detail, setDetail] = useState<Detail>()
  const [gaps, setGaps] = useState<EventPage>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const session = useRef<Session>({ version: 0, busy: false })
  const results = useRef<HTMLDivElement>(null)

  const reset = useCallback((reason = '') => {
    release(session.current)
    setBusy(false)
    setPage(undefined)
    setMetrics(undefined)
    setDetail(undefined)
    setGaps(undefined)
    setError(reason)
  }, [])

  useEffect(() => {
    const current = session.current
    const hide = () => {
      if (document.hidden && state.protection?.encrypted) {
        reset('expired')
        setFilters(blank)
      }
    }
    document.addEventListener('visibilitychange', hide)
    return () => {
      document.removeEventListener('visibilitychange', hide)
      release(current)
    }
  }, [reset, state.protection?.encrypted])

  function focusResults() {
    window.requestAnimationFrame(() => {
      results.current?.focus({ preventScroll: true })
      results.current?.scrollIntoView({ block: 'start' })
    })
  }

  async function read<T>(request: Record<string, unknown>, apply: (value: T) => void) {
    const current = session.current
    if (current.busy) return
    const version = ++current.version
    current.busy = true
    setBusy(true)
    setError('')
    const { ok, data } = await postCommand<Reply<T>>({ command: 'history-v1', request })
    if (version !== current.version) {
      // 关闭页面时检索可能尚未返回。只释放这次请求创建的快照。
      if ((request.action === 'open' || request.action === 'pulse') && ok && data?.ok) {
        release({ snapshot: (data.result as ObjectPage).snapshot, version: 0, busy: false })
      }
      return
    }
    if (!ok || !data?.ok || !data.result) {
      const code = data && !data.ok && data.code || 'unavailable'
      reset(code)
      if (code === 'locked' || code === 'unavailable') void refresh()
      return
    }
    window.clearTimeout(current.expiry)
    current.busy = false
    setBusy(false)
    apply(data.result)
    const seconds = Math.min(state.protection?.autoLockSecs || 300, 300)
    current.expiry = window.setTimeout(() => {
      reset('expired')
      if (state.protection?.encrypted) {
        setFilters(blank)
        void refresh()
      }
    }, seconds * 1000)
    focusResults()
  }

  function search() {
    if (session.current.busy) return
    const request = openRequest(filters)
    reset()
    if (typeof request === 'string') return setError(request)
    if (pulse) {
      const { min_unix_ns, max_unix_ns, limit } = request
      void read<PulsePage>({ action: 'pulse', series, min_unix_ns, max_unix_ns, limit, pending_pid: pendingPid }, (value) => {
        session.current.snapshot = value.snapshot
        setMetrics(value)
      })
      return
    }
    void read<ObjectPage>(request, (value) => {
      session.current.snapshot = value.snapshot
      setPage(value)
    })
  }

  function field(name: keyof typeof blank) {
    return {
      id: 'history-' + name,
      value: filters[name],
      disabled: busy,
      autoComplete: 'off',
      onChange: (event: React.ChangeEvent<HTMLInputElement>) => {
        if (page || metrics || error) reset()
        setFilters({ ...filters, [name]: event.target.value })
      },
    }
  }

  const snapshot = metrics?.snapshot ?? page?.snapshot
  const inspect = (id: string) => void read<Detail>({ action: 'detail', snapshot, id }, setDetail)
  const back = () => {
    setDetail(undefined)
    setGaps(undefined)
    focusResults()
  }
  const events = gaps ?? detail?.history
  function move(step: Step) {
    if (metrics) void read<PulsePage>({ action: 'pulse_page', snapshot, step, pending_pid: pendingPid }, setMetrics)
    else if (gaps) void read<EventPage>({ action: 'gaps', snapshot, step }, setGaps)
    else if (detail) {
      void read<EventPage>({ action: 'events', snapshot, step, id: detail.profile.id },
        (history) => setDetail({ ...detail, history }))
    } else void read<ObjectPage>({ action: 'page', snapshot, step }, setPage)
  }
  const matches = page?.result
  return (
    <>
      {!events && (
        <Card className={card.className} data-kind={card.kind}>
          <CardContent>
            <form className='flex flex-col gap-3' onSubmit={(event) => { event.preventDefault(); search() }}>
              <div className='flex items-end flex-wrap gap-2'>
                <div className='min-w-0 flex-1 basis-48 grid gap-2'>
                  {pulse ? (
                    <>
                      <Label htmlFor='history-series'>{zh ? '性能指标' : 'Performance metric'}</Label>
                      <Select value={series} disabled={busy} onValueChange={(name) => { reset(); setSeries(name) }}>
                        <SelectTrigger id='history-series' className='w-full min-w-0'><SelectValue /></SelectTrigger>
                        <SelectContent>
                          {pulseSeries.map(([key, en, cn]) => (
                            <SelectItem key={key} value={key}>{zh ? cn : en}</SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </>
                  ) : (
                    <>
                      <Label htmlFor='history-text'>{zh ? '关键词' : 'Search terms'}</Label>
                      <Input {...field('text')} type='search'
                        placeholder={zh ? '名称、路径、标识或事件类型' : 'Name, path, ID or event type'} />
                    </>
                  )}
                </div>
                <Button size='sm' disabled={busy} type='submit'>
                  {matches || metrics ? <RefreshCw /> : <Search />}
                  {matches || metrics ? (zh ? '刷新结果' : 'Refresh results') : (zh ? '检索' : 'Search')}
                </Button>
                <Button size='sm' type='button' variant='outline' disabled={busy}
                  onClick={() => { reset(); setFilters(blank); setSeries('memory.used.bytes'); setIncludePending(true) }}>
                  {zh ? '清空' : 'Clear'}
                </Button>
              </div>
              {pulse && (livePid ? (
                <div role='group' aria-label={zh ? '保存状态' : 'Save status'} className='flex flex-wrap items-center gap-2'>
                  {[true, false].map((pending) => (
                    <Button key={String(pending)} type='button' size='sm' disabled={busy}
                      variant={includePending === pending ? 'default' : 'outline'}
                      aria-pressed={includePending === pending}
                      onClick={() => {
                        if (includePending !== pending) { reset(); setIncludePending(pending) }
                      }}>
                      {pending ? (zh ? '含待保存' : 'Include pending') : (zh ? '仅已保存' : 'Saved only')}
                    </Button>
                  ))}
                  <span className='text-xs text-muted-foreground'>
                    {zh ? '检索不会触发保存。' : 'Searching does not trigger a save.'}
                  </span>
                </div>
              ) : (
                <p className='text-xs text-muted-foreground'>
                  {zh ? '当前仅显示已保存数据。未加密工作区开启 Pulse 实时监视后可查看待保存读数。'
                    : 'Showing saved data. Pending readings are available during live Pulse monitoring in an unencrypted workspace.'}
                </p>
              ))}
              <div className={pulse ? 'grid grid-cols-1 gap-3 lg:grid-cols-2' : 'grid grid-cols-1 gap-3 lg:grid-cols-2 2xl:grid-cols-4'}>
                {!pulse && <>
                  <div className='min-w-0 grid gap-2'>
                    <Label htmlFor='history-kind'>{zh ? '对象类型' : 'Object type'}</Label>
                    <Input {...field('kind')} list='history-kinds' placeholder={zh ? '全部类型' : 'Any type'} />
                    <datalist id='history-kinds'>
                      {['mode', 'baseline', 'application', 'software', 'process', 'network-flow'].map((k) => <option key={k} value={k} />)}
                    </datalist>
                  </div>
                  <div className='min-w-0 grid gap-2'>
                    <Label htmlFor='history-source'>{zh ? '来源' : 'Source'}</Label>
                    <Input {...field('source')} list='history-sources' placeholder={zh ? '全部来源' : 'Any source'} />
                    <datalist id='history-sources'>
                      {['core.hybrid', 'winstrata.modes', ...state.plugins.map((p) => p.id)].map((k) => <option key={k} value={k} />)}
                    </datalist>
                  </div>
                </>}
                <div className='min-w-0 grid gap-2'>
                  <Label htmlFor='history-from'>{pulse ? (zh ? '采样起始时间' : 'Samples from') : zh ? '事件起始时间' : 'Events from'}</Label>
                  <Input {...field('from')} type='datetime-local' />
                </div>
                <div className='min-w-0 grid gap-2'>
                  <Label htmlFor='history-through'>{pulse ? (zh ? '采样结束时间' : 'Samples through') : zh ? '事件结束时间' : 'Events through'}</Label>
                  <Input {...field('through')} type='datetime-local' />
                </div>
              </div>
              <p className='text-xs text-muted-foreground'>
                {pulse ? (zh ? '默认显示最新一页。留空不限时间，包含结束分钟。翻页保持检索时的状态，点“刷新结果”查看变化。'
                  : 'Opens on the latest page. Leave times blank for all dates. The last minute is included. Pages keep the original save status. Refresh results to see changes.') : zh ? '留空检索全部可见对象。时间按本地时区，包含结束分钟。时间只限制事件与缺口，保留没有匹配事件的对象。' :
                  'Leave fields blank to browse all visible objects. Local times include the last minute. The range limits events and gaps only. Objects with no matching events stay visible.'}
              </p>
            </form>
          </CardContent>
        </Card>
      )}
      {error && <Alert variant='destructive'><AlertDescription role='alert'>
        {message(error, zh)}
      </AlertDescription></Alert>}
      <div tabIndex={-1} ref={results} className='min-w-0 flex flex-col gap-3 outline-none' aria-busy={busy}>
        {busy && <p role='status' className='text-sm text-muted-foreground'>{zh ? '正在读取已保存的记录…' : 'Reading saved records…'}</p>}
        {metrics ? (
          <PulseList page={metrics} busy={busy} move={move} zh={zh} />
        ) : page && matches ? (
          <>
            <div className='flex flex-wrap gap-2 items-center justify-between'>
              {events ? (
                <Button variant='outline' size='sm' disabled={busy} onClick={back}><ArrowLeft />
                  {zh ? '返回检索结果' : 'Back to results'}
                </Button>
              ) : (
                <Button variant='outline' size='sm' disabled={busy}
                  onClick={() => void read<EventPage>({ action: 'gaps', snapshot, step: 'last' }, setGaps)}>
                  <History />{zh ? '采集缺口' : 'Collection gaps'}
                </Button>
              )}
              <p role='status' className='text-xs text-muted-foreground break-all'>
                {zh ? '提交' : 'Commit'} {page.commit} · {zh ? '本页' : 'On this page'} {events ? events.events.length : matches.hits.length}
                {!events && ' · ' + (matches.elapsed_us / 1000).toFixed(2) + ' ms'}
              </p>
            </div>
            {(events?.events.length ?? matches.hits.length) > 8 && (
              <PageActions edges={events ?? page} busy={busy} zh={zh} move={move} />
            )}
            {detail && <ObjectEvidence detail={detail} zh={zh} busy={busy} inspect={inspect} />}
            {detail?.profile.ambiguous_device ? (
              <Alert><AlertDescription>
                {zh ? '多台设备使用了同一对象类型与标识，无法确定事件归属。此处只展示对象本身的证据。' :
                  'Several devices refer to the same object type and ID. The device is uncertain, so only the object’s own evidence is shown.'}
              </AlertDescription></Alert>
            ) : events ? (
              <EventList page={events} zh={zh} gaps={!!gaps} />
            ) : (
              <ObjectList page={page} zh={zh} busy={busy} inspect={inspect} />
            )}
            <PageActions edges={events ?? page} busy={busy} zh={zh} move={move} />
          </>
        ) : !error && !busy && (
          <p className='text-sm text-muted-foreground'>
            {pulse ? (zh ? '选择指标后点击“检索”。只展示实际测得的值，未采集和缓存读数不计入历史。'
              : 'Choose a metric and select Search. Only measured points appear. Missing and cached readings are excluded.') : zh ? '点击“检索”读取当前工作区。打开对象可查看证据与关联，点击“采集缺口”可查看暂停或遗漏。' :
              'Select Search to read the current workspace. Open an object to trace evidence or select Collection gaps to review pauses and losses.'}
          </p>
        )}
      </div>
    </>
  )
}

function HistoryTime({ ns, zh, precision }: { ns: string; zh: boolean; precision?: string }) {
  const local = eventTime(ns, zh ? 'zh-CN' : 'en')
  const split = local.lastIndexOf(' ')
  return (
    <>
      <p className='ws-num break-normal max-md:text-xs'>
        {local.slice(0, split + 1)}<span className='whitespace-nowrap'>{local.slice(split + 1)}</span>
      </p>
      <p className='text-xs text-muted-foreground break-normal'>{ns} ns
        {precision && ' · ' + (zh ? '精度 ' : 'Precision ') + precision + ' ns'}
      </p>
    </>
  )
}

function PulseList({ page, zh, busy, move }: {
  page: PulsePage; zh: boolean; busy: boolean; move: (step: Step) => void
}) {
  const state = useHost()
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const name = page.series.slice('pulse.'.length)
  const label = pulseSeries.find(([key]) => key === name)?.[zh ? 2 : 1] ?? name
  const { points } = page
  const peak = points.length ? points.reduce((a, b) => BigInt(a.value) > BigInt(b.value) ? a : b) : undefined
  return (
    <>
      <div className='flex flex-wrap justify-between items-center gap-2'>
        <p role='status' className='text-sm text-muted-foreground'>
          {zh ? '提交' : 'Commit'} {page.commit} · {zh ? '本页' : 'On this page'} {points.length}
          {page.tail && <> · {zh ? '范围内待保存' : 'Pending in range'} {page.tail.count}</>}
          {peak && <> · {zh ? '本页峰值' : 'Page peak'} {pulseValue(name, peak.value)}</>}
        </p>
        <PageActions edges={page} move={move} busy={busy} zh={zh} />
      </div>
      <Card className={card.className} data-kind={card.kind}>
        <CardHeader>
          <CardTitle>{label}</CardTitle>
          <CardDescription className='break-all'>{page.series}</CardDescription>
        </CardHeader>
        <CardContent className='flex flex-col gap-3'>
          {(page.tail?.gap || page.tail?.blocked) && (
            <Alert>
              <AlertDescription>
                {page.tail.gap && (zh ? '当前监视期间存在缺口或保存结果不明。' : 'This monitoring session has gaps or unconfirmed writes. ')}
                {page.tail.blocked && (zh ? '最近一次保存未全部完成。' : 'The last save was incomplete. ')}
                <Link className='underline' to='/telemetry'>{zh ? '查看状态与重试' : 'Check status and retry'}</Link>
              </AlertDescription>
            </Alert>
          )}
          {!points.length ? (
            <p role='status' className='text-sm'>
              {zh ? '当前范围内没有符合条件的实测值。可扩大时间范围或选择其他指标。'
                : 'No matching measurements in this range. Widen the range or choose another metric.'}
              {' '}<Link className='underline' to='/telemetry'>{zh ? '检查采样与保存' : 'Check sampling and saving'}</Link>
            </p>
          ) : (
            <Table className='table-fixed'>
              <TableHeader><TableRow>
                <TableHead className='w-1/2'>{zh ? '本地时间' : 'Local time'}</TableHead>
                <TableHead>{zh ? '实测值' : 'Measurement'}</TableHead>
              </TableRow></TableHeader>
              <TableBody>
                {points.map(({ unix_ns, value, pending }, index) => (
                  <TableRow key={unix_ns + '-' + index}>
                    <TableCell className='whitespace-normal break-all'>
                      <HistoryTime ns={unix_ns} zh={zh} />
                    </TableCell>
                    <TableCell className='whitespace-normal break-all'>
                      <p className='ws-num'>{pulseValue(name, value)}</p>
                      {page.tail && (
                        <Badge variant={pending ? 'secondary' : 'outline'}>
                          {pending ? (zh ? '待保存' : 'Pending') : (zh ? '已保存' : 'Saved')}
                        </Badge>
                      )}
                      {pulseUnit(name) && <p className='text-xs text-muted-foreground'>
                        {zh ? '原值' : 'Raw'} {value} {pulseUnit(name)}
                      </p>}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>
      <PageActions edges={page} move={move} busy={busy} zh={zh} />
    </>
  )
}

function PageActions({ edges, busy, zh, move }: {
  edges: Edges; busy: boolean; zh: boolean; move: (step: Step) => void
}) {
  const { previous, next } = edges
  if (!previous && !next) return null
  return (
    <nav className='flex flex-wrap items-center justify-end gap-2' aria-label={zh ? '翻页' : 'Browse pages'}>
      <Button size='sm' variant='ghost' disabled={busy || !previous} onClick={() => move('first')}>
        {zh ? '首页' : 'First'}
      </Button>
      <Button size='sm' variant='outline' disabled={busy || !previous} onClick={() => previous && move({ previous })}>
        <ArrowLeft />{zh ? '上一页' : 'Previous'}
      </Button>
      <Button size='sm' variant='outline' disabled={busy || !next} onClick={() => next && move({ next })}>
        {zh ? '下一页' : 'Next'}<ArrowRight />
      </Button>
      <Button size='sm' variant='ghost' disabled={busy || !next} onClick={() => move('last')}>
        {zh ? '末页' : 'Last'}
      </Button>
    </nav>
  )
}

type Inspect = { zh: boolean; busy: boolean; inspect: (id: string) => void }

function ObjectList({ page, zh, busy, inspect }: Inspect & { page: ObjectPage }) {
  const state = useHost()
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const { hits, missing_sources, unauthorized_excluded } = page.result
  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardHeader>
        <CardTitle>{zh ? '已保存的对象' : 'Saved objects'}</CardTitle>
        <CardDescription>
          {zh ? '按标识排序，每页最多 24 项。翻页保持同一份结果，刷新后可见新记录。' :
            'Ordered by ID, up to 24 per page. Pages share one snapshot. Refresh for new records.'}
        </CardDescription>
      </CardHeader>
      <CardContent className='flex flex-col gap-3'>
        {!hits.length ? (
          <p className='text-sm' role='status'>
            {zh ? '没有匹配对象。可清空条件后重新检索，或查看采集缺口。' :
              'No matching objects. Clear the filters and search again, or check collection gaps.'}
          </p>
        ) : (
          <Table className='table-fixed'>
            <TableHeader>
              <TableRow>
                <TableHead className='w-1/2'>{zh ? '对象与类型' : 'Object and type'}</TableHead>
                <TableHead>{zh ? '来源与记录' : 'Sources and records'}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {hits.map((item) => (
                <TableRow key={item.id}>
                  <TableCell className='whitespace-normal break-all'>
                    <Button variant='link' className='underline underline-offset-4 p-0 h-auto max-w-full text-left whitespace-normal justify-start'
                      disabled={busy} onClick={() => inspect(item.id)}>
                      <span className='break-all'>{item.label}</span>
                    </Button>
                    <p className='ws-mono text-xs text-muted-foreground'>{item.kind}{item.label !== item.id && ' · ' + item.id}</p>
                    {item.matched_fields[0] !== 'all' && (
                      <p className='text-xs'>{zh ? '命中 ' : 'Matched '}{item.matched_fields.join(' · ')}</p>
                    )}
                  </TableCell>
                  <TableCell className='whitespace-normal break-all'>
                    <p className='ws-mono text-xs'>{item.sources.join(' · ')}</p>
                    <p className='text-xs text-muted-foreground mt-1'>
                      {item.ambiguous_device ? (zh ? '事件归属不明' : 'Ambiguous device') :
                        item.event_count + (zh ? ' 条事件' : ' events')} · {item.relation_count} {zh ? '条关联' : 'links'}
                    </p>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
        {unauthorized_excluded > 0 && (
          <p className='text-xs text-muted-foreground'>{zh ? '已排除范围外的记录。' : 'Out-of-scope records were excluded.'}</p>
        )}
        {missing_sources.length > 0 && (
          <p className='text-xs text-muted-foreground break-all'>
            {zh ? '本次扫描未见的来源 ' : 'Sources absent from this scan '}{missing_sources.join(' · ')}
          </p>
        )}
      </CardContent>
    </Card>
  )
}

function describe(value: string, zh: boolean) {
  const labels: Record<string, [string, string]> = {
    observed: ['实测', 'Observed'], inferred: ['推断', 'Inferred'], unknown: ['未知', 'Unknown'],
    reconstructed: ['重建', 'Reconstructed'], complete: ['完整', 'Complete'], partial: ['部分', 'Partial'],
    paused: ['暂停采集', 'Collection paused'], lost: ['记录丢失', 'Records lost'],
    filtered: ['已过滤', 'Filtered'], sampled: ['抽样', 'Sampled'], source_failure: ['来源故障', 'Source failure'],
  }
  return labels[value]?.[zh ? 0 : 1] ?? value
}

function ObjectEvidence({ detail, zh, busy, inspect }: Inspect & { detail: Detail }) {
  const state = useHost()
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const { profile, graph } = detail
  const nodes = new Map(graph.nodes.map((node) => [node.id, node]))
  const peer = (id: string) => {
    const node = nodes.get(id)
    if (id === profile.id) return <span className='font-medium break-all'>{profile.label}</span>
    if (!node || node.kind === 'unresolved') {
      return <span className='break-all'>{id} ({zh ? '未解析' : 'Unresolved'})</span>
    }
    return (
      <Button variant='link' className='underline underline-offset-4 p-0 h-auto max-w-full whitespace-normal text-left'
        disabled={busy} onClick={() => inspect(id)}>
        <span className='break-all'>{node.label} · {node.kind}</span>
      </Button>
    )
  }
  return (
    <Card key={profile.id} className={card.className} data-kind={card.kind}>
      <CardHeader>
        <div className='flex flex-wrap items-start justify-between gap-2 min-w-0'>
          <div className='min-w-0 flex-1'>
            <CardTitle className='break-all'>{profile.label}</CardTitle>
            <CardDescription className='ws-mono break-all'>{profile.kind} · {profile.id}</CardDescription>
          </div>
          <PinPreviewDialog rootId={profile.id} rootLabel={profile.label} rootKind={profile.kind} disabled={busy} />
        </div>
      </CardHeader>
      <CardContent className='flex flex-col gap-3 text-sm'>
        <h2 className='font-medium'>{zh ? '对象依据与来源' : 'Object evidence and sources'}</h2>
        {profile.provenance.map((row) => (
          <div className='flex flex-wrap items-center gap-2' key={row.source}>
            <Badge variant='secondary'>{describe(row.confidence, zh)}</Badge>
            <span className='break-all'>{row.source}</span>
            <span className='ws-mono text-xs text-muted-foreground break-all'>{row.evidence}</span>
          </div>
        ))}
        {profile.missing_sources.length > 0 && (
          <p className='text-xs text-muted-foreground break-all'>
            {zh ? '此对象未见的来源 ' : 'Sources absent for this object '}{profile.missing_sources.join(' · ')}
          </p>
        )}
        <details>
          <summary className='cursor-pointer font-medium'>{zh ? '原始属性' : 'Original attributes'}</summary>
          <pre className='ws-mono whitespace-pre-wrap break-all text-xs mt-2'>{profile.attributes}</pre>
        </details>
        <h2 className='font-medium'>{zh ? '两层内的关联' : 'Relationships within two steps'}</h2>
        {!graph.edges.length && (
          <p className='text-xs text-muted-foreground'>{zh ? '没有可见的关联。' : 'No visible relationships.'}</p>
        )}
        {graph.edges.map((edge, i) => (
          <div key={i} className='flex flex-wrap gap-2 items-center'>
            {peer(edge.from)}<span className='text-xs text-muted-foreground break-all'>{edge.kind} →</span>{peer(edge.to)}
          </div>
        ))}
        {graph.truncated && <p className='text-xs'>{zh ? '仅显示部分关联。打开相关对象可继续查看。' : 'Some links are omitted. Open a related object to continue.'}</p>}
      </CardContent>
    </Card>
  )
}

function EventList({ page, zh, gaps }: { page: EventPage; zh: boolean; gaps: boolean }) {
  const state = useHost()
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardHeader>
        <CardTitle>{gaps ? (zh ? '采集缺口' : 'Collection gaps') : (zh ? '关联事件' : 'Related events')}</CardTitle>
        <CardDescription>
          {gaps ? (zh ? '仅列出指定来源和时段内记录的缺口。对象类型和关键词不适用。' :
            'Recorded gaps for the selected source and time range. Object type and search terms do not apply.') :
            (zh ? '显示时段内此对象的所有来源。' : 'Includes every source for this object in the selected time range.')}
          {' '}{zh ? '默认从最新一页开始，每页按本地时间升序。' : 'Opens at the last page. Each page runs from earlier to later in local time.'}
        </CardDescription>
      </CardHeader>
      <CardContent>
        {page.events.length === 0 ? (
          <p className='text-sm' role='status'>{gaps ? (zh ? '未找到记录的缺口。' : 'No recorded gaps found.') :
            (zh ? '此时段没有关联事件。' : 'No related events in this time range.')}</p>
        ) : (
          <Table className='table-fixed'>
            <TableHeader>
              <TableRow>
                <TableHead className='w-1/2'>{zh ? '时间与来源' : 'Time and source'}</TableHead>
                <TableHead>{gaps ? (zh ? '原因与范围' : 'Reason and range') : (zh ? '事件与证据' : 'Event and evidence')}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {page.events.map(({ source, time, sequence, record }) => (
                <TableRow key={JSON.stringify([source.device, source.provider, source.epoch, sequence])}>
                  <TableCell className='whitespace-normal break-all'>
                    <HistoryTime ns={time.unix_ns} zh={zh} precision={time.precision_ns} />
                    <p className='mt-1'>{source.provider}</p>
                    <p className='ws-mono text-xs text-muted-foreground'>{source.device} · {source.epoch} · #{sequence}</p>
                  </TableCell>
                  <TableCell className='whitespace-normal break-all'>
                    {record.kind === 'gap' ? (
                      <>
                        <p>{describe(record.reason, zh)}</p>
                        <p className='text-xs text-muted-foreground'>
                          {record.range ? '#' + record.range.first + ' – #' + record.range.last :
                            (zh ? '来源未提供缺口序号范围' : 'No sequence range supplied')}
                        </p>
                      </>
                    ) : (
                      <>
                        <p>{record.event_type}</p>
                        <p className='text-xs'>
                          {describe(record.attribution.kind, zh)} · {describe(record.completeness.kind, zh)}
                          {record.completeness.reason && ' · ' + record.completeness.reason}
                        </p>
                        <p className='ws-mono text-xs text-muted-foreground'>
                          {record.attribution.evidence ?? (zh ? '未提供证据' : 'No evidence supplied')}
                        </p>
                      </>
                    )}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </CardContent>
    </Card>
  )
}
