import { useCallback, useLayoutEffect, useRef, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { RefreshCw } from 'lucide-react'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import { Checkbox } from '../vendor/shadcn-admin/src/components/ui/checkbox'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { normalizeUiStyle, postCommand, runningPhase } from './api'
import { copyFor, requestCount, resolveLanguage } from './copy'
import { eventTime } from './history-query'
import {
  PERSISTENCE_FILTER_KINDS,
  PERSISTENCE_PAGE_LIMIT,
  kindAllowedForIds,
  persistenceClearRequest,
  persistenceOpenRequest,
  persistencePage,
  persistencePageRequest,
  type PersistenceFilterKind,
  type PersistenceFlag,
  type PersistenceIds,
  type PersistencePage,
  type PersistenceRow,
  type PersistenceRowKind,
  type ServicesCoverage,
  type StartupCoverage,
} from './persistence-query'
import { cardSurface, providerStep, useHost, usePrivateView, useRefreshState } from './shell'

type ActiveCursor = {
  ids: PersistenceIds
  sample: string
  reader?: number
}

const FLAG_LABELS: Record<PersistenceFlag, [string, string]> = {
  auto_start: ['自动启动', 'Auto-start'],
  non_system_path: ['非系统路径', 'Non-system path'],
  unquoted_spaces: ['未加引号的空格路径', 'Unquoted spaces in path'],
  config_unavailable: ['配置读取受限', 'Config unavailable'],
  exit_nonzero: ['退出码非零', 'Non-zero exit code'],
  binary_absent: ['配置路径文件缺失', 'Configured binary absent'],
  disabled: ['已停用', 'Disabled'],
  partial_read: ['部分读取', 'Partial read'],
  machine_scope: ['本机范围', 'Machine scope'],
}

const ROW_KIND_LABELS: Record<PersistenceRowKind, [string, string]> = {
  service: ['服务', 'Service'],
  driver: ['驱动', 'Driver'],
  startup: ['启动项', 'Startup'],
  task: ['计划任务', 'Task'],
}

const FILTER_KIND_LABELS: Record<PersistenceFilterKind, [string, string]> = {
  all: ['全部', 'All'],
  service: ['服务', 'Services'],
  driver: ['驱动', 'Drivers'],
  startup: ['启动项', 'Startup'],
  task: ['计划任务', 'Tasks'],
}

const SERVICES_COVERAGE_LABELS: Record<ServicesCoverage, [string, string]> = {
  complete: ['完整配置', 'Complete'],
  active_only: ['仅活动服务', 'Active only'],
  partial: ['部分覆盖', 'Partial'],
}

const STARTUP_COVERAGE_LABELS: Record<StartupCoverage, [string, string]> = {
  windows: ['Windows 启动配置', 'Windows startup'],
  host_files: ['宿主启动文件', 'Host files'],
  partial: ['部分覆盖', 'Partial'],
}

const STATE_LABELS: Record<string, [string, string]> = {
  running: ['运行中', 'Running'],
  stopped: ['已停止', 'Stopped'],
  paused: ['已暂停', 'Paused'],
  disabled: ['已停用', 'Disabled'],
  enabled: ['已开启', 'Active'],
  'start-pending': ['启动中', 'Start pending'],
  'stop-pending': ['停止中', 'Stop pending'],
  'continue-pending': ['恢复中', 'Continue pending'],
  'pause-pending': ['暂停中', 'Pause pending'],
  unknown: ['未知', 'Unknown'],
}

function rowStateLabel(state: string, zh: boolean): string {
  return STATE_LABELS[state]?.[zh ? 0 : 1] ?? state
}

function errorText(code: string, zh: boolean): string {
  switch (code) {
    case 'unavailable':
      return zh
        ? '未能及时取得新读数。请稍后重新核对，或先只选一个来源。'
        : 'A fresh reading was unavailable. Try again shortly or select just one source.'
    case 'busy':
      return zh ? '同时查看的请求较多，请稍后再试。' : 'Several requests are in progress. Try again shortly.'
    case 'paused':
      return zh
        ? '所选采集器已暂停。请在插件中心或服务页恢复采集后再试。'
        : 'A selected collector is paused. Resume collection in Plugins or Service and try again.'
    case 'missing':
      return zh
        ? '本次分页采样已失效或被释放，请重新核对。'
        : 'This paged sample is no longer active. Run a fresh check.'
    case 'resource_limit':
      return zh
        ? '结果超出当前传输限制，请稍后重试或缩小所选来源。'
        : 'The sample exceeded the transfer limit. Retry shortly or narrow the selected sources.'
    case 'forbidden':
      return zh
        ? '当前会话无权读取此视图。请确认保险库已解锁且所选插件正在运行。'
        : 'Unavailable for this session. Confirm the vault is unlocked and the selected plugins are running.'
    default:
      return zh
        ? '未能读取共享服务与启动项配置。请核对监测目录和插件运行状态后再试。'
        : 'Could not read shared services and startup configuration. Check the monitoring folder and plugin status, then try again.'
  }
}

export function PersistenceReading() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const locale = resolveLanguage(state.language, state.systemLocale)
  const zh = locale === 'zh-CN'
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const { scope, optedIn } = state.onboarding
  const security = state.plugins.find((p) => p.id === 'strata.security')
  const services = state.plugins.find((p) => p.id === 'strata.services')
  const startup = state.plugins.find((p) => p.id === 'strata.startup')

  const missingScope = !scope.roots.length
    ? (zh ? '请先在设置中选择监测目录并保存。' : 'Select a folder to monitor in Settings and save first.')
    : undefined

  const step = providerStep(
    state,
    [security],
    zh
      ? '在插件中心开启 StrataSecurity，可在详情中核对所需权限。'
      : 'Turn on StrataSecurity in Plugins. Open its details to review required permissions.',
    missingScope,
  )

  const servicesReady = !!services?.enabled && optedIn.includes(services.id) && !services.pending.length
  const startupReady = !!startup?.enabled && optedIn.includes(startup.id) && !startup.pending.length
  const servicesPhase = servicesReady ? runningPhase(services) : null
  const startupPhase = startupReady ? runningPhase(startup) : null
  const servicesPid = servicesPhase === 'running' ? services?.pid ?? null : null
  const startupPid = startupPhase === 'running' ? startup?.pid ?? null : null

  const identity = JSON.stringify([
    state.user,
    state.storage,
    state.selectedRoot,
    state.protection,
    scope,
    security?.pid ?? null,
  ])

  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardHeader>
        <div className='flex flex-wrap items-center justify-between gap-2'>
          <CardTitle role='heading' aria-level={2}>
            {zh ? '共享服务与启动项核对' : 'Shared services & startup check'}
          </CardTitle>
          <div className='flex flex-wrap items-center gap-1.5'>
            <Button size='sm' variant='outline' asChild>
              <Link to='/activity/dependencies'>{copy.dependencyView}</Link>
            </Button>
            <Button size='sm' variant='outline' asChild>
              <Link to='/plugins'>{copy.plugins}</Link>
            </Button>
          </div>
        </div>
        <CardDescription>
          {zh
            ? '选择要核对的来源。每页显示 24 项，可筛选带标记的配置。核对不会修改系统，离开或隐藏页面会清空结果。'
            : 'Choose what to check. Review 24 items per page or filter for flagged settings. This check leaves system settings unchanged. Results clear when you leave or hide the page.'}
        </CardDescription>
      </CardHeader>
      <CardContent className='flex min-w-0 flex-col gap-3'>
        {step ? (
          <div className='flex flex-wrap items-center justify-between gap-2' role='status'>
            <p className='text-sm text-muted-foreground'>{step[2]}</p>
            <Button size='sm' variant='outline' asChild>
              <Link to={step[0]}>{step[1]}</Link>
            </Button>
          </div>
        ) : security?.pid ? (
          <PersistenceInspection
            key={identity}
            securityPid={security.pid}
            servicesPid={servicesPid}
            startupPid={startupPid}
            servicesReady={servicesReady}
            startupReady={startupReady}
            servicesPhase={servicesPhase}
            startupPhase={startupPhase}
            locale={locale}
            zh={zh}
          />
        ) : null}
      </CardContent>
    </Card>
  )
}

type InspectionProps = {
  securityPid: number
  servicesPid: number | null
  startupPid: number | null
  servicesReady: boolean
  startupReady: boolean
  servicesPhase: 'running' | 'paused' | null
  startupPhase: 'running' | 'paused' | null
  locale: string
  zh: boolean
}

function PersistenceInspection({
  securityPid,
  servicesPid,
  startupPid,
  servicesReady,
  startupReady,
  servicesPhase,
  startupPhase,
  locale,
  zh,
}: InspectionProps) {
  const state = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const [wantServices, setWantServices] = useState(true)
  const [wantStartup, setWantStartup] = useState(true)
  const [kind, setKind] = useState<PersistenceFilterKind>('all')
  const [flaggedOnly, setFlaggedOnly] = useState(false)
  const [page, setPage] = useState<PersistencePage | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const pending = useRef<AbortController | null>(null)
  const displayed = useRef<ActiveCursor | null>(null)
  const inFlightIds = useRef<PersistenceIds | null>(null)

  const effectiveServicesPid = wantServices && servicesPid !== null ? servicesPid : null
  const effectiveStartupPid = wantStartup && startupPid !== null ? startupPid : null
  const hasSource = effectiveServicesPid !== null || effectiveStartupPid !== null

  const release = useCallback((cursor: ActiveCursor | null) => {
    if (!cursor) return
    const cmd = persistenceClearRequest(cursor.ids, cursor.sample, cursor.reader)
    if (cmd) void postCommand(cmd)
  }, [])

  const discard = useCallback(() => {
    pending.current?.abort()
    pending.current = null
    inFlightIds.current = null
    release(displayed.current)
    displayed.current = null
  }, [release])

  const reset = useCallback(() => {
    discard()
    setPage(null)
    setKind('all')
    setFlaggedOnly(false)
    setBusy(false)
    setError('')
  }, [discard])

  usePrivateView(reset, discard)

  // 任一已绑定的提供方退出、暂停或重启更换 PID 时，在浏览器绘制前立即清空并释放游标。
  useLayoutEffect(() => {
    const activeIds = displayed.current?.ids ?? inFlightIds.current
    if (!activeIds) return
    const servicesChanged = activeIds.servicesPid !== null && activeIds.servicesPid !== servicesPid
    const startupChanged = activeIds.startupPid !== null && activeIds.startupPid !== startupPid
    if (servicesChanged || startupChanged || activeIds.securityPid !== securityPid) {
      reset()
    }
  }, [securityPid, servicesPid, startupPid, reset])

  function toggleSource(which: 'services' | 'startup', checked: boolean) {
    if (busy) return
    discard()
    setPage(null)
    setKind('all')
    setFlaggedOnly(false)
    setError('')
    if (which === 'services') setWantServices(checked)
    else setWantStartup(checked)
  }

  async function openCheck() {
    if (document.hidden || pending.current || !hasSource) return
    const ids: PersistenceIds = {
      securityPid,
      servicesPid: effectiveServicesPid,
      startupPid: effectiveStartupPid,
    }
    const openKind: PersistenceFilterKind = kindAllowedForIds(ids, kind) ? kind : 'all'
    const cmd = persistenceOpenRequest(ids, openKind)
    if (!cmd) return

    // 新一轮核对先释放上次的读者，恢复显示全部匹配项。
    discard()
    const task = new AbortController()
    pending.current = task
    inFlightIds.current = ids
    const isCurrent = () => !task.signal.aborted && !document.hidden && pending.current === task
    setBusy(true)
    setError('')
    setPage(null)
    setKind(openKind)
    setFlaggedOnly(false)

    let received: ActiveCursor | null = null
    try {
      // 不对首个 open 传递 abort signal，确保卸载或隐藏后迟到的响应仍能凭精确 { sample, reader } 释放。
      const reply = await postCommand<unknown>(cmd)
      const raw = reply.data as { sample?: unknown; reader?: unknown } | undefined
      if (raw && typeof raw.sample === 'string' && raw.sample.length > 0) {
        const reader = typeof raw.reader === 'number' && Number.isInteger(raw.reader) ? raw.reader : undefined
        received = { ids, sample: raw.sample, reader }
      }
      if (!isCurrent()) return
      await refresh()
      if (!isCurrent()) return
      const valid = reply.ok
        ? persistencePage(reply.data, ids, { kind: openKind, flaggedOnly: false, offset: 0 })
        : null
      if (!valid) {
        setError(reply.error || 'invalid_record')
        return
      }
      displayed.current = { ids, sample: valid.sample, reader: valid.reader }
      received = null
      setPage(valid)
    } catch {
      if (isCurrent()) {
        setError('unavailable')
        await refresh()
      }
    } finally {
      release(received)
      if (pending.current === task) {
        pending.current = null
        inFlightIds.current = null
        setBusy(false)
      }
    }
  }

  async function loadPage(nextKind: PersistenceFilterKind, nextFlaggedOnly: boolean, nextOffset: number) {
    const active = displayed.current
    if (document.hidden || pending.current || !active || !page) return
    if (!kindAllowedForIds(active.ids, nextKind)) return
    const cmd = persistencePageRequest(
      active.ids,
      active.sample,
      nextKind,
      nextFlaggedOnly,
      nextOffset,
      active.reader,
    )
    if (!cmd) return

    const task = new AbortController()
    pending.current = task
    inFlightIds.current = active.ids
    const isCurrent = () => !task.signal.aborted && !document.hidden && pending.current === task
    setBusy(true)
    setError('')
    try {
      const reply = await postCommand<unknown>(cmd, task.signal)
      if (!isCurrent()) return
      const valid = reply.ok
        ? persistencePage(
            reply.data,
            active.ids,
            { kind: nextKind, flaggedOnly: nextFlaggedOnly, offset: nextOffset },
            page,
          )
        : null
      if (!valid) {
        release(displayed.current)
        displayed.current = null
        setPage(null)
        setKind('all')
        setFlaggedOnly(false)
        setError(reply.error || 'invalid_record')
        await refresh()
        return
      }
      setKind(valid.kind)
      setFlaggedOnly(valid.flaggedOnly)
      setPage(valid)
    } catch {
      if (isCurrent()) {
        release(displayed.current)
        displayed.current = null
        setPage(null)
        setError('unavailable')
        await refresh()
      }
    } finally {
      if (pending.current === task) {
        pending.current = null
        inFlightIds.current = null
        setBusy(false)
      }
    }
  }

  const live = state.run === 'live' && !state.paused
  const sourceGuide = (
    name: string,
    ready: boolean,
    phase: 'running' | 'paused' | null,
  ): [string, string] => {
    if (!live) {
      return ['/service', zh ? '在服务页启动或恢复实时监控' : 'Start or resume live monitoring in Service']
    }
    if (phase === 'paused') {
      return ['/plugins', zh ? `${name} 已暂停，前往插件中心恢复` : `${name} is paused — resume in Plugins`]
    }
    if (ready) {
      return ['/plugins', zh ? `${name} 已停止，前往插件中心重新开启` : `${name} is stopped — restart in Plugins`]
    }
    return ['/plugins', zh ? `在插件中心开启 ${name}` : `Turn on ${name} in Plugins`]
  }

  const servicesGuide = servicesPid === null ? sourceGuide('StrataServices', servicesReady, servicesPhase) : null
  const startupGuide = startupPid === null ? sourceGuide('StrataStartup', startupReady, startupPhase) : null
  const prevOffset = page && page.offset > 0 ? Math.max(0, page.offset - PERSISTENCE_PAGE_LIMIT) : null
  const rangeStart = page && page.matched > 0 ? page.offset + 1 : 0
  const rangeEnd = page ? page.offset + page.rows.length : 0

  return (
    <>
      <div className='flex min-w-0 flex-col gap-2'>
        <div className='flex min-w-0 flex-wrap items-center gap-x-4 gap-y-2'>
          <label className='flex min-w-0 items-center gap-2 text-sm'>
            <Checkbox
              checked={effectiveServicesPid !== null}
              disabled={busy || servicesPid === null}
              onCheckedChange={(checked) => toggleSource('services', checked === true)}
            />
            <span>{zh ? 'StrataServices（服务与驱动）' : 'StrataServices (services & drivers)'}</span>
          </label>
          {servicesGuide ? (
            <Link className='text-xs underline text-primary' to={servicesGuide[0]}>
              {servicesGuide[1]}
            </Link>
          ) : null}
        </div>
        <div className='flex min-w-0 flex-wrap items-center gap-x-4 gap-y-2'>
          <label className='flex min-w-0 items-center gap-2 text-sm'>
            <Checkbox
              checked={effectiveStartupPid !== null}
              disabled={busy || startupPid === null}
              onCheckedChange={(checked) => toggleSource('startup', checked === true)}
            />
            <span>{zh ? 'StrataStartup（启动项与计划任务）' : 'StrataStartup (startup & scheduled tasks)'}</span>
          </label>
          {startupGuide ? (
            <Link className='text-xs underline text-primary' to={startupGuide[0]}>
              {startupGuide[1]}
            </Link>
          ) : null}
        </div>
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Button size='sm' disabled={busy || !hasSource} onClick={() => void openCheck()}>
          <RefreshCw className='size-3.5' />
          {busy
            ? (zh ? '正在读取…' : 'Reading…')
            : page
              ? (zh ? '重新核对' : 'Check again')
              : (zh ? '核对服务与启动项' : 'Check services & startup')}
        </Button>
        {busy || page || error ? (
          <Button size='sm' variant='outline' onClick={reset}>
            {busy ? (zh ? '取消' : 'Cancel') : (zh ? '清除结果' : 'Clear results')}
          </Button>
        ) : null}
        <Link className='text-xs underline text-primary' to='/settings'>
          {copy.pluginsScope}
        </Link>
      </div>

      {!hasSource ? (
        <p className='text-xs text-muted-foreground' role='status'>
          {zh
            ? '至少勾选一个运行中的数据源（StrataServices 或 StrataStartup）即可发起只读核对。'
            : 'Select at least one running source (StrataServices or StrataStartup) to run a read-only check.'}
        </p>
      ) : null}

      {error ? (
        <div role='alert' className='flex flex-wrap items-center gap-2 text-sm'>
          <span className='text-destructive'>{errorText(error, zh)}</span>
          <Link className='underline text-primary' to='/plugins'>{copy.plugins}</Link>
          <Link className='underline text-primary' to='/settings'>{copy.settings}</Link>
        </div>
      ) : null}

      {page ? (
        <div className='flex min-w-0 flex-col gap-3'>
          <div className='flex min-w-0 flex-wrap items-center gap-2 text-xs text-muted-foreground' role='status'>
            <Badge variant='secondary'>
              {zh ? `共 ${page.total} 项` : `${page.total} total`}
            </Badge>
            <Badge variant='outline'>
              {zh ? `带标记 ${page.counts.flagged} 项` : `${page.counts.flagged} flagged`}
            </Badge>
            {page.requests !== undefined && page.requests > 1 ? (
              <Badge variant='secondary'>{requestCount(zh, page.requests)}</Badge>
            ) : null}
            {page.servicesSequence && page.servicesSampledNs && page.servicesCoverage ? (
              <span>
                {zh ? '服务样本' : 'Services'} #{page.servicesSequence} · {eventTime(page.servicesSampledNs, locale)} · {SERVICES_COVERAGE_LABELS[page.servicesCoverage][zh ? 0 : 1]}
              </span>
            ) : null}
            {page.startupSequence && page.startupSampledNs && page.startupCoverage ? (
              <span>
                {zh ? '启动项样本' : 'Startup'} #{page.startupSequence} · {eventTime(page.startupSampledNs, locale)} · {STARTUP_COVERAGE_LABELS[page.startupCoverage][zh ? 0 : 1]}
              </span>
            ) : null}
            <span>
              {zh ? '核查于' : 'Checked'} {eventTime(page.checkedNs, locale)}
            </span>
          </div>

          {page.partial ? (
            <p className='text-xs text-muted-foreground' role='alert'>
              {zh
                ? '仅显示部分结果：采样可能达到上限，或部分服务、驱动、注册表/计划任务读取受限。'
                : 'Partial results: the sample reached a transfer limit or some services, drivers, registry keys or scheduled tasks were restricted.'}
            </p>
          ) : null}

          <div className='flex min-w-0 flex-wrap items-center justify-between gap-2'>
            <div className='flex flex-wrap items-center gap-1.5'>
              {PERSISTENCE_FILTER_KINDS.map((choice) => {
                const allowed = kindAllowedForIds(
                  { securityPid: page.securityPid, servicesPid: page.servicesPid, startupPid: page.startupPid },
                  choice,
                )
                const count = choice === 'all'
                  ? page.total
                  : choice === 'service'
                    ? page.counts.services
                    : choice === 'driver'
                      ? page.counts.drivers
                      : choice === 'startup'
                        ? page.counts.startup
                        : page.counts.tasks
                return (
                  <Button
                    key={choice}
                    size='sm'
                    variant={page.kind === choice ? 'default' : 'outline'}
                    aria-pressed={page.kind === choice}
                    disabled={busy || !allowed}
                    onClick={() => void loadPage(choice, page.flaggedOnly, 0)}
                  >
                    {FILTER_KIND_LABELS[choice][zh ? 0 : 1]} ({count})
                  </Button>
                )
              })}
            </div>

            <label className='flex items-center gap-2 text-sm'>
              <Checkbox
                checked={flaggedOnly}
                disabled={busy}
                onCheckedChange={(checked) => void loadPage(page.kind, checked === true, 0)}
              />
              <span>{zh ? '仅看需关注项' : 'Flagged items only'}</span>
            </label>
          </div>

          <p className='text-xs text-muted-foreground'>
            {zh
              ? '“仅看需关注项”仅按客观配置标记筛选（如自动启动、非系统路径、未加引号的空格路径、退出码非零、文件缺失或读取受限），仅呈现事实配置。翻页与筛选直接复用本次缓存，不触发二次采集。'
              : '“Flagged items only” filters by objective configuration markers (auto-start, non-system path, unquoted spaces, non-zero exit code, absent binary or limited read) as factual configuration only. Paging and filtering reuse this cached sample without re-sampling.'}
          </p>

          {page.rows.length > 0 ? (
            <Table className='w-full table-fixed text-sm' aria-label={zh ? '服务与启动项配置表' : 'Services and startup configuration table'}>
              <TableHeader>
                <TableRow>
                  <TableHead className='whitespace-normal align-top'>
                    {zh ? '名称与路径' : 'Entry & path'}
                  </TableHead>
                  <TableHead className='w-36 whitespace-normal align-top'>
                    {zh ? '状态与来源' : 'Status & source'}
                  </TableHead>
                  <TableHead className='w-44 whitespace-normal align-top'>
                    {zh ? '客观配置标记' : 'Configuration flags'}
                  </TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {page.rows.map((row) => (
                  <PersistenceTableRow key={`${row.kind}:${row.id}`} row={row} zh={zh} />
                ))}
              </TableBody>
            </Table>
          ) : (
            <p className='text-sm text-muted-foreground' role='status'>
              {zh ? '当前筛选条件下没有条目。' : 'No entries match the current filter.'}
            </p>
          )}

          <div className='flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground'>
            <span>
              {zh
                ? `当前显示 ${rangeStart}–${rangeEnd} / 匹配 ${page.matched} 项（每页最多 ${PERSISTENCE_PAGE_LIMIT} 行）`
                : `Showing ${rangeStart}–${rangeEnd} of ${page.matched} matched (up to ${PERSISTENCE_PAGE_LIMIT} rows per page)`}
            </span>
            <div className='flex items-center gap-2'>
              <Button
                size='sm'
                variant='outline'
                disabled={busy || prevOffset === null}
                onClick={() => {
                  if (prevOffset !== null) void loadPage(page.kind, page.flaggedOnly, prevOffset)
                }}
              >
                {zh ? '上一页' : 'Previous'}
              </Button>
              <Button
                size='sm'
                variant='outline'
                disabled={busy || page.nextOffset === null}
                onClick={() => {
                  if (page.nextOffset !== null) void loadPage(page.kind, page.flaggedOnly, page.nextOffset)
                }}
              >
                {zh ? '下一页' : 'Next'}
              </Button>
            </div>
          </div>
        </div>
      ) : null}
    </>
  )
}

function PersistenceTableRow({ row, zh }: { row: PersistenceRow; zh: boolean }) {
  return (
    <TableRow>
      <TableCell className='whitespace-normal break-all align-top'>
        <div className='flex flex-wrap items-center gap-1.5'>
          <Badge variant='outline'>{ROW_KIND_LABELS[row.kind][zh ? 0 : 1]}</Badge>
          <span className='font-medium'>{row.name}</span>
        </div>
        {row.path ? (
          <div className='mt-1 ws-mono text-xs text-muted-foreground'>{row.path}</div>
        ) : null}
        {row.detail ? (
          <div className='mt-0.5 break-words text-xs text-muted-foreground'>{row.detail}</div>
        ) : null}
      </TableCell>
      <TableCell className='whitespace-normal break-words align-top'>
        <div>{rowStateLabel(row.state, zh)}</div>
        {row.origin ? (
          <div className='text-xs text-muted-foreground'>{row.origin}</div>
        ) : null}
        {row.scope ? (
          <div className='text-xs text-muted-foreground'>{row.scope}</div>
        ) : null}
        {row.principal ? (
          <div className='text-xs text-muted-foreground'>{row.principal}</div>
        ) : null}
      </TableCell>
      <TableCell className='whitespace-normal break-words align-top'>
        {row.flags.length > 0 ? (
          <div className='flex flex-wrap gap-1'>
            {row.flags.map((flag) => (
              <Badge key={flag} variant='secondary'>
                {FLAG_LABELS[flag][zh ? 0 : 1]}
              </Badge>
            ))}
          </div>
        ) : (
          <span className='text-xs text-muted-foreground'>—</span>
        )}
      </TableCell>
    </TableRow>
  )
}
