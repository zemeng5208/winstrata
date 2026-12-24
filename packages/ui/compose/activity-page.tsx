import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { Check, Copy, Download, Pause, Play, RefreshCw, ShieldAlert } from 'lucide-react'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { downloadExport, formatBytes, postCommand, runningPhase, toCsv } from './api'
import { copyFor, requestCount, resolveLanguage } from './copy'
import { cardSurface, useHost, usePrivateView, useRefreshState } from './shell'
import { DependencyReading } from './dependency-reading'
import { SecurityReading } from './security-reading'

const systemPluginIds = [
  'strata.process',
  'strata.services',
  'strata.startup',
  'strata.trace',
  'strata.registry',
  'strata.env',
] as const

type SortKey = 'plan' | 'name' | 'phase'
type ProcSortKey = 'cpu' | 'memory' | 'disk' | 'handles' | 'ioOps' | 'threads' | 'name'
type CategoryFilter = 'all' | 'app' | 'browser' | 'dev' | 'system' | 'winstrata'
type AuditFilter = 'all' | 'flagged' | 'elevated' | 'wow64' | 'temp_exec'

export type ProcessEntry = {
  pid: number
  parentPid: number
  parentName?: string | null
  name: string
  category: string
  cpuPct: number | null
  kernelCpuMs?: number | null
  userCpuMs?: number | null
  memoryBytes: number | null
  privateBytes: number | null
  peakMemoryBytes?: number | null
  pageFaults?: number | null
  threads: number
  handles: number | null
  readBytes: number | null
  writeBytes: number | null
  readBps: number | null
  writeBps: number | null
  ioOps?: number | null
  sessionId?: number | null
  arch?: string
  elevated?: boolean | null
  integrity?: string
  startedUnixSec?: number | null
  uptimeSec?: number | null
  path: string | null
  pathZone?: string
  auditFlags?: string[]
  access: string
}

export type SoftwareGroup = {
  key: string
  name: string
  category: string
  count: number
  cpuPct: number | null
  kernelCpuMs?: number
  userCpuMs?: number
  memoryBytes: number
  privateBytes: number
  peakMemoryBytes?: number
  threads: number
  handles: number
  readBps: number
  writeBps: number
  readBytes: number
  writeBytes: number
  totalIoOps?: number
  elevatedCount?: number
  flaggedCount?: number
  pathZone?: string
  archSummary?: string
  auditFlags?: string[]
  oldestUptimeSec?: number | null
  samplePath: string | null
  pids: number[]
}

export type ProcessSnapshot = {
  ok: boolean
  platform: string
  logicalCpus: number
  elapsedMs: number | null
  totalProcesses: number
  totalThreads: number
  totalHandles: number
  totalMemoryBytes: number
  sampledCpuPct: number | null
  restrictedCount: number
  elevatedCount?: number
  flaggedCount?: number
  wow64Count?: number
  session0Count?: number
  groups: SoftwareGroup[]
  processes: ProcessEntry[]
}

function formatRate(bps: number | null | undefined): string {
  if (bps == null || !Number.isFinite(bps)) return '—'
  if (bps === 0) return '0 B/s'
  return `${formatBytes(bps)}/s`
}

function formatUptime(sec: number | null | undefined, zh: boolean): string {
  if (sec == null || !Number.isFinite(sec) || sec < 0) return '—'
  if (sec < 60) return `${Math.round(sec)}s`
  if (sec < 3600) return `${Math.floor(sec / 60)}m ${Math.round(sec % 60)}s`
  const h = Math.floor(sec / 3600)
  const m = Math.floor((sec % 3600) / 60)
  if (h < 48) return `${h}h ${m}m`
  const d = Math.floor(h / 24)
  return zh ? `${d}天 ${h % 24}h` : `${d}d ${h % 24}h`
}

function formatCpuMs(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms)) return '—'
  if (ms < 1000) return `${Math.round(ms)} ms`
  const s = ms / 1000
  if (s < 60) return `${s.toFixed(1)}s`
  const m = Math.floor(s / 60)
  return `${m}m ${(s % 60).toFixed(0)}s`
}

function integrityMeta(integrity: string | undefined, elevated: boolean | null | undefined, zh: boolean): { label: string; cls: string } {
  switch (integrity) {
    case 'system':
      return { label: zh ? 'SYSTEM 核级' : 'SYSTEM', cls: 'ws-badge-purple' }
    case 'high':
      return { label: elevated ? (zh ? '高完整性 · 提权' : 'High · Elev') : (zh ? '高完整性' : 'High'), cls: 'ws-badge-red' }
    case 'medium':
      return { label: elevated ? (zh ? '中完整性 · 提权' : 'Med · Elev') : (zh ? '中完整性' : 'Medium'), cls: 'ws-badge-blue' }
    case 'low':
    case 'untrusted':
      return { label: zh ? '低完整性沙箱' : 'Low / Sandbox', cls: 'ws-badge-green' }
    case 'restricted':
      return { label: zh ? '受系统保护' : 'Protected', cls: 'ws-badge-amber' }
    default:
      if (elevated) return { label: zh ? '已提权' : 'Elevated', cls: 'ws-badge-red' }
      return { label: zh ? '标准' : 'Standard', cls: 'ws-badge-blue' }
  }
}

function pathZoneMeta(zone: string | undefined, zh: boolean): { label: string; cls: string } {
  switch (zone) {
    case 'system32':
      return { label: 'System32', cls: 'ws-badge-blue' }
    case 'program_files':
      return { label: 'ProgramFiles', cls: 'ws-badge-green' }
    case 'appdata_temp':
      return { label: zh ? 'Temp/下载目录' : 'Temp / Downloads', cls: 'ws-badge-red' }
    case 'user_profile':
      return { label: zh ? '用户目录' : 'User Profile', cls: 'ws-badge-amber' }
    case 'windows_other':
      return { label: 'Windows', cls: 'ws-badge-blue' }
    case 'other':
      return { label: zh ? '非系统卷' : 'Custom Path', cls: 'ws-badge-purple' }
    default:
      return { label: zh ? '路径受限' : 'Path Restricted', cls: 'ws-badge-amber' }
  }
}

function auditFlagLabel(flag: string, zh: boolean): { label: string; cls: string } {
  switch (flag) {
    case 'temp_or_downloads_exec':
      return { label: zh ? '临时/下载目录执行' : 'Temp/Downloads Exec', cls: 'ws-badge-red' }
    case 'elevated':
      return { label: zh ? '管理员提权令牌' : 'Elevated Token', cls: 'ws-badge-red' }
    case 'session0_non_system_path':
      return { label: zh ? 'Session 0 非系统路径' : 'Session 0 Non-Sys Path', cls: 'ws-badge-amber' }
    case 'wow64_32bit':
      return { label: 'WOW64 32-bit', cls: 'ws-badge-purple' }
    case 'high_handles':
      return { label: zh ? '高句柄占用 (≥5K)' : 'High Handles (≥5K)', cls: 'ws-badge-amber' }
    case 'high_memory':
      return { label: zh ? '大内存工作集 (≥2G)' : 'High RAM (≥2G)', cls: 'ws-badge-amber' }
    case 'restricted_handle':
      return { label: zh ? '句柄访问受限' : 'Restricted Handle', cls: 'ws-badge-blue' }
    default:
      return { label: flag, cls: 'ws-badge-blue' }
  }
}

function categoryMeta(cat: string, zh: boolean): { label: string; color: string; bg: string } {
  switch (cat) {
    case 'browser':
      return { label: zh ? '浏览器' : 'Browser', color: '#0284c7', bg: 'rgb(14 165 233 / 0.14)' }
    case 'dev':
      return { label: zh ? '开发工具' : 'Dev', color: '#7c3aed', bg: 'rgb(124 58 237 / 0.14)' }
    case 'winstrata':
      return { label: 'WinStrata', color: '#059669', bg: 'rgb(16 185 129 / 0.14)' }
    case 'system':
      return { label: zh ? '系统服务' : 'System', color: '#64748b', bg: 'rgb(100 116 139 / 0.14)' }
    default:
      return { label: zh ? '桌面应用' : 'App', color: '#2563eb', bg: 'rgb(37 99 235 / 0.14)' }
  }
}

type SharedSample = {
  sourcePid: number
  appsPid: number
  requests: number
  sequence: string
  sampledNs: string
  precisionNs: string | null
  partial: boolean
  programs: {
    name: string
    image: string
    logicalBytes: string
    allocatedBytes: string | null
    processes: { pid: number; name: string; startedNs: string }[]
  }[]
}

export function SharedActivityPage() {
  return <ActivitySourcePage view='apps' />
}

export function DependencyPage() {
  return <ActivitySourcePage view='dependencies' />
}

export function SecurityPage() {
  return <ActivitySourcePage view='security' />
}

function ActivitySourcePage({ view }: { view: 'apps' | 'dependencies' | 'security' }) {
  const dependencies = view === 'dependencies'
  const security = view === 'security'
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const surface = cardSurface(state.theme, state.uiStyle ?? undefined)
  const { scope, complete, optedIn } = state.onboarding
  const source = state.plugins.find((p) => p.id === 'strata.process')
  const consumer = state.plugins.find((p) => p.id === (security ? 'strata.security' : dependencies ? 'strata.dependency' : 'strata.apps'))
  const providers = security ? [consumer] : [source, consumer]
  const plugin = security ? 'StrataSecurity' : dependencies ? 'StrataDependency' : 'StrataApps'
  const ready = providers.every((p) => p && p.enabled && !p.pending.length && optedIn.includes(p.id))
  const live = state.run === 'live' && !state.paused
  const locked = !state.protection || state.protection.locked
  const needsProcessScope = !scope.watchProcesses && !scope.processes.length
  const missingScope = !scope.roots.length || (!security && needsProcessScope)
  const paused = providers.some((p) => runningPhase(p) === 'paused')
  const running = providers.every((p) => runningPhase(p) === 'running' && p?.pid)
  const identity = JSON.stringify([
    state.user, state.storage, state.selectedRoot, state.protection, scope, security ? null : source, consumer,
  ])

  let step: [string, string, string] | null = null
  if (locked) {
    step = ['/settings', copy.settings, copy.unlockFirst]
  } else if (!complete) {
    step = ['/', copy.overview, zh ? '请先在概览中完成初始设置。' : 'Finish setup in Overview first.']
  } else if (missingScope) {
    step = ['/settings', copy.settings, security
      ? (zh ? '请先选择监测目录并保存。' : 'Select a folder to monitor and save your settings.')
      : zh
      ? `选择程序所在目录，勾选“${copy.watchProcesses}”或填入进程名，然后保存。`
      : `Choose the program folder. Select “${copy.watchProcesses}” or enter process names, then save.`]
  } else if (!ready) {
    step = ['/plugins', copy.plugins, security
      ? (zh ? '在插件中心启用 StrataSecurity，可在详情中核对权限。' : 'Check permissions and enable StrataSecurity in Plugins.')
      : zh
      ? `在插件中心分别启用 StrataProcess 和 ${plugin}。查看详情可核对所需权限。`
      : `Enable StrataProcess and ${plugin} in Plugins. Check their details for required permissions.`]
  } else if (!live) {
    step = ['/service', copy.service, zh ? '请启动或恢复实时监控。' : 'Start or resume live monitoring.']
  } else if (!state.plugins.some((p) => p.pid)) {
    step = ['/service', copy.service, zh
      ? `监控已开启，采集器尚未连接。请在“${copy.service}”中依次选择“${copy.pause}”和“${copy.resume}”，重新连接已启用的插件。`
      : `Monitoring is on. To reconnect enabled plugins, go to ${copy.service} and select ${copy.pause}, then ${copy.resume}.`]
  } else if (paused || !running) {
    step = ['/plugins', copy.plugins, paused
      ? (zh ? '采集已暂停。在插件中心恢复采集后再查看。' : 'Collection is paused. Resume it in Plugins.')
      : (zh ? '采集器已停止。请在插件中心关闭已停止的插件，再重新启用。' : 'In Plugins, turn the stopped plugin off and back on.')]
  }

  return (
    <section className='flex min-w-0 flex-col gap-3'>
      <Card className={surface.className} data-kind={surface.kind}>
        <CardHeader>
          <div className='flex flex-wrap items-center justify-between gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>{security ? copy.securityView : dependencies ? copy.dependencyView : copy.sharedActivity}</h1>
            <Button size='sm' variant='outline' asChild>
              <Link to='/activity'>{copy.activityNav}</Link>
            </Button>
          </div>
          <CardDescription>
            {security ? (zh
              ? '只读检查系统设置、证书存储和所选文件的属性。再次检查可对比本页的两次结果。'
              : 'Check system settings, certificate stores and selected file attributes. Check again to compare two readings on this page.')
              : dependencies ? (zh
              ? '选择 1 至 8 个程序，查看进程实际加载的库和关联服务。关闭程序后保留选择，再检查一次即可对比。'
              : 'Choose 1 to 8 programs to see the libraries they load and related services. Keep the selection and check again after closing a program to compare.')
              : zh
              ? '每次查看只取下一次进程采样。相同程序文件的进程合并显示，文件大小只统计一次。结果只在本页显示。'
              : 'Each view uses the next process sample. Processes that run the same file are grouped together and its size is counted once. Results stay on this page.'}
          </CardDescription>
        </CardHeader>
        <CardContent className='flex min-w-0 flex-col gap-3'>
          {step ? (
            <div className='flex flex-wrap items-center justify-between gap-2' role='status'>
              <p className='text-sm'>{step[2]}</p>
              <Button size='sm' asChild><Link to={step[0]}>{step[1]}</Link></Button>
            </div>
          ) : security && consumer?.pid ? (
            <SecurityReading key={identity} securityPid={consumer.pid}
              needsProcessScope={needsProcessScope}
              sourcePid={!needsProcessScope && source?.enabled && optedIn.includes(source.id) &&
                !source.pending.length && runningPhase(source) === 'running' ? source.pid ?? null : null} />
          ) : source?.pid && consumer?.pid ? (
            dependencies
              ? <DependencyReading key={identity} sourcePid={source.pid} dependencyPid={consumer.pid} />
              : <SharedReading key={identity} sourcePid={source.pid} appsPid={consumer.pid} />
          ) : null}
        </CardContent>
      </Card>
    </section>
  )
}

function SharedReading({ sourcePid, appsPid }: { sourcePid: number; appsPid: number }) {
  const state = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const locale = resolveLanguage(state.language, state.systemLocale)
  const zh = locale === 'zh-CN'
  const surface = cardSurface(state.theme, state.uiStyle ?? undefined)
  const [sample, setSample] = useState<SharedSample | null>(null)
  const processCount = sample?.programs.reduce((count, program) => count + program.processes.length, 0) ?? 0
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const request = useRef<AbortController | null>(null)
  const time = (ns: string) => new Date(Number(BigInt(ns) / 1000000n)).toLocaleString(locale)
  const precision = (ns: string) => {
    const value = BigInt(ns)
    if (value % 1000000n === 0n) return `${value / 1000000n} ms`
    if (value % 1000n === 0n) return `${value / 1000n} µs`
    return `${value} ns`
  }
  const clear = useCallback(() => {
    request.current?.abort()
    request.current = null
    setBusy(false)
    setError(null)
    setSample(null)
  }, [])

  const cancel = useCallback(() => request.current?.abort(), [])
  usePrivateView(clear, cancel)

  const read = async () => {
    if (document.hidden || request.current) return
    const current = new AbortController()
    request.current = current
    setBusy(true)
    setSample(null)
    setError(null)
    const result = await postCommand<SharedSample>({ command: 'shared-activity', sourcePid, appsPid }, current.signal)
    if (current.signal.aborted) return
    // 重新核对工作区和锁定状态。晚到的上一次请求不能恢复已清除的结果。
    await refresh()
    if (current.signal.aborted || document.hidden) return
    request.current = null
    setBusy(false)
    const data = result.data
    if (result.ok && data.sourcePid === sourcePid && data.appsPid === appsPid && Array.isArray(data.programs)) {
      setSample(data)
    } else {
      setError(result.error ?? 'unavailable')
    }
  }

  return (
    <>
      <div className='flex flex-wrap items-center gap-2'>
        <Button size='sm' disabled={busy} onClick={() => void read()}>
          <RefreshCw className='size-3.5' />
          {busy
            ? (zh ? '等待下一次采样…' : 'Waiting for a sample…')
            : sample ? (zh ? '重新取样' : 'Take another sample') : (zh ? '查看运行软件' : 'View running apps')}
        </Button>
        {sample || busy || error ? (
          <Button size='sm' variant='outline' onClick={clear}>
            {busy ? (zh ? '取消查看' : 'Cancel') : (zh ? '清除结果' : 'Clear results')}
          </Button>
        ) : null}
        <Link className='text-xs underline text-primary' to='/settings'>{copy.pluginsScope}</Link>
      </div>
      <p className='text-xs text-muted-foreground'>
        {zh
          ? '仅显示符合目录、进程、文件类型和软件筛选的程序。最多显示 128 个进程。离开页面或锁定后清除。'
          : 'Folder, process, file type and app filters apply. Up to 128 processes are shown. Leaving this page or locking clears the view.'}
      </p>
      {error ? (
        <p role='alert' className='text-sm text-destructive'>
          {error === 'resource_limit'
            ? (zh ? '选择范围过大，请在设置中缩小范围后再试。' : 'Narrow the monitoring scope in Settings and try again.')
            : error === 'busy' ? (zh ? '同时查看的请求较多，请稍后再试。' : 'Several requests are in progress. Try again shortly.')
            : error === 'host_unavailable' ? copy.stateFailed
            : (zh ? '无法读取本次采样。请检查授权范围和插件状态，然后重试。' : 'Could not read this sample. Check the scope and plugin status, then try again.')}
        </p>
      ) : null}
      {sample ? (
        <>
          <div role='status' className='flex flex-wrap items-center gap-2 text-xs'>
            <Badge variant='secondary'>{zh ? '样本' : 'Sample'} #{sample.sequence}</Badge>
            <span>{time(sample.sampledNs)}</span>
            <span>{requestCount(zh, sample.requests)}</span>
            <span>{sample.programs.length} {zh ? '个程序文件' : sample.programs.length === 1 ? 'program file' : 'program files'}</span>
            <span>{processCount} {zh ? '个进程' : processCount === 1 ? 'process' : 'processes'}</span>
            {sample.precisionNs ? (
              <span>{zh ? '时间精度' : 'Time precision'} {precision(sample.precisionNs)}</span>
            ) : null}
          </div>
          {sample.partial ? (
            <p role='alert' className='text-sm text-muted-foreground'>
              {zh ? '仅显示部分结果。采样达到上限或有文件无法核对，可缩小范围重试。' : 'Partial results. The sample reached a limit or a file could not be verified. Try a narrower scope.'}
            </p>
          ) : null}
          {!sample.programs.length ? (
            <p className='text-sm'>{zh ? '没有可显示的程序。请在所选目录中启动符合条件的程序，再重新取样。' : 'No matching apps to show. Start a matching program in the selected folder and take another sample.'}</p>
          ) : null}
          {sample.programs.map((program) => (
            <Card key={program.image} className={`${surface.className} min-w-0 gap-2 py-3`} data-kind={surface.kind}>
              <CardHeader className='min-w-0 px-3'>
                <div className='flex min-w-0 flex-wrap items-center justify-between gap-2'>
                  <CardTitle role='heading' aria-level={2} className='min-w-0 break-all text-sm'>{program.name}</CardTitle>
                  <div className='flex flex-wrap gap-2 text-xs text-muted-foreground'>
                    <span>{zh ? '文件大小' : 'File size'} {formatBytes(Number(program.logicalBytes))}</span>
                    <span>
                      {zh ? '占用空间' : 'Size on disk'}{' '}
                      {program.allocatedBytes === null
                        ? (zh ? '未知' : 'Unknown')
                        : formatBytes(Number(program.allocatedBytes))}
                    </span>
                  </div>
                </div>
                <CardDescription className='break-all text-xs'>{program.image}</CardDescription>
              </CardHeader>
              <CardContent className='min-w-0 px-3'>
                <Table aria-label={program.name}>
                  <TableHeader>
                    <TableRow>
                      <TableHead>PID</TableHead>
                      <TableHead>{zh ? '进程' : 'Process'}</TableHead>
                      <TableHead>{zh ? '启动时间' : 'Started'}</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {program.processes.map((process) => (
                      <TableRow key={process.pid}>
                        <TableCell className='ws-mono'>{process.pid}</TableCell>
                        <TableCell className='whitespace-normal break-all'>{process.name}</TableCell>
                        <TableCell className='whitespace-normal'>{time(process.startedNs)}</TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </CardContent>
            </Card>
          ))}
        </>
      ) : null}
    </>
  )
}

export function ActivityPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'

  // Live Task-Manager-Grade Process Monitor State
  const [snap, setSnap] = useState<ProcessSnapshot | null>(null)
  const [procBusy, setProcBusy] = useState(false)
  const [procError, setProcError] = useState<string | null>(null)
  const [autoRefresh, setAutoRefresh] = useState(true)
  const [viewMode, setViewMode] = useState<'groups' | 'flat'>('groups')
  const [catFilter, setCatFilter] = useState<CategoryFilter>('all')
  const [auditFilter, setAuditFilter] = useState<AuditFilter>('all')
  const [procQuery, setProcQuery] = useState('')
  const [procRegex, setProcRegex] = useState(false)
  const [procSort, setProcSort] = useState<ProcSortKey>('memory')
  const [procAsc, setProcAsc] = useState(false)
  const [expandedKey, setExpandedKey] = useState<string | null>(null)
  const [expandedPid, setExpandedPid] = useState<number | null>(null)
  const [copiedId, setCopiedId] = useState<string | null>(null)

  const copyText = useCallback((id: string, text: string) => {
    void navigator.clipboard?.writeText(text).then(() => {
      setCopiedId(id)
      window.setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1600)
    })
  }, [])

  const fetchProcesses = useCallback(async () => {
    setProcBusy(true)
    try {
      const res = await postCommand({ command: 'process-query' })
      if (res.ok && res.data && typeof res.data === 'object') {
        setSnap(res.data as ProcessSnapshot)
        setProcError(null)
      } else if (res.error) {
        setProcError(res.error)
      }
    } catch (err) {
      setProcError(String(err))
    } finally {
      setProcBusy(false)
    }
  }, [])

  useEffect(() => {
    void fetchProcesses()
  }, [fetchProcesses])

  useEffect(() => {
    if (!autoRefresh) return
    const id = window.setInterval(() => {
      if (!document.hidden) void fetchProcesses()
    }, 2000)
    return () => window.clearInterval(id)
  }, [autoRefresh, fetchProcesses])

  const filteredGroups = useMemo(() => {
    const raw = snap?.groups ?? []
    let regex: RegExp | null = null
    if (procRegex && procQuery.trim()) {
      try {
        regex = new RegExp(procQuery.trim(), 'i')
      } catch {
        regex = null
      }
    }
    const q = procQuery.trim().toLowerCase()
    const list = raw.filter((g) => {
      if (catFilter !== 'all' && g.category !== catFilter) return false
      const flags = g.auditFlags ?? []
      if (auditFilter === 'flagged' && (g.flaggedCount ?? 0) === 0 && flags.length === 0) return false
      if (auditFilter === 'elevated' && (g.elevatedCount ?? 0) === 0 && !flags.includes('elevated')) return false
      if (auditFilter === 'wow64' && g.archSummary !== 'wow64-x86' && g.archSummary !== 'mixed' && !flags.includes('wow64_32bit')) return false
      if (auditFilter === 'temp_exec' && g.pathZone !== 'appdata_temp' && !flags.includes('temp_or_downloads_exec')) return false
      if (q) {
        const hay = `${g.name} ${g.samplePath ?? ''} ${g.pathZone ?? ''} ${g.archSummary ?? ''} ${flags.join(' ')} ${g.pids.join(' ')}`
        if (regex) return regex.test(hay)
        return hay.toLowerCase().includes(q)
      }
      return true
    })
    list.sort((a, b) => {
      let cmp = 0
      if (procSort === 'cpu') cmp = (a.cpuPct ?? -1) - (b.cpuPct ?? -1)
      else if (procSort === 'memory') cmp = a.memoryBytes - b.memoryBytes
      else if (procSort === 'disk') cmp = (a.readBps + a.writeBps) - (b.readBps + b.writeBps)
      else if (procSort === 'handles') cmp = a.handles - b.handles
      else if (procSort === 'ioOps') cmp = (a.totalIoOps ?? 0) - (b.totalIoOps ?? 0)
      else if (procSort === 'threads') cmp = a.threads - b.threads
      else cmp = a.name.localeCompare(b.name)
      return procAsc ? cmp : -cmp
    })
    return list
  }, [snap, catFilter, auditFilter, procQuery, procRegex, procSort, procAsc])

  const filteredProcesses = useMemo(() => {
    const raw = snap?.processes ?? []
    let regex: RegExp | null = null
    if (procRegex && procQuery.trim()) {
      try {
        regex = new RegExp(procQuery.trim(), 'i')
      } catch {
        regex = null
      }
    }
    const q = procQuery.trim().toLowerCase()
    const list = raw.filter((p) => {
      if (catFilter !== 'all' && p.category !== catFilter) return false
      const flags = p.auditFlags ?? []
      if (auditFilter === 'flagged' && flags.length === 0) return false
      if (auditFilter === 'elevated' && !p.elevated && p.integrity !== 'high' && p.integrity !== 'system') return false
      if (auditFilter === 'wow64' && p.arch !== 'wow64-x86') return false
      if (auditFilter === 'temp_exec' && p.pathZone !== 'appdata_temp' && !flags.includes('temp_or_downloads_exec')) return false
      if (q) {
        const hay = `${p.name} ${p.pid} ${p.parentPid} ${p.parentName ?? ''} ${p.path ?? ''} ${p.integrity ?? ''} ${p.pathZone ?? ''} ${p.arch ?? ''} ${flags.join(' ')}`
        if (regex) return regex.test(hay)
        return hay.toLowerCase().includes(q)
      }
      return true
    })
    list.sort((a, b) => {
      let cmp = 0
      if (procSort === 'cpu') cmp = (a.cpuPct ?? -1) - (b.cpuPct ?? -1)
      else if (procSort === 'memory') cmp = (a.memoryBytes ?? 0) - (b.memoryBytes ?? 0)
      else if (procSort === 'disk') cmp = ((a.readBps ?? 0) + (a.writeBps ?? 0)) - ((b.readBps ?? 0) + (b.writeBps ?? 0))
      else if (procSort === 'handles') cmp = (a.handles ?? 0) - (b.handles ?? 0)
      else if (procSort === 'ioOps') cmp = (a.ioOps ?? 0) - (b.ioOps ?? 0)
      else if (procSort === 'threads') cmp = a.threads - b.threads
      else cmp = a.name.localeCompare(b.name)
      return procAsc ? cmp : -cmp
    })
    return list
  }, [snap, catFilter, auditFilter, procQuery, procRegex, procSort, procAsc])

  const processesByGroup = useMemo(() => {
    const map = new Map<string, ProcessEntry[]>()
    for (const p of snap?.processes ?? []) {
      const k = p.name.toLowerCase()
      const arr = map.get(k) ?? []
      arr.push(p)
      map.set(k, arr)
    }
    return map
  }, [snap])

  const maxGroupMem = useMemo(
    () => Math.max(1, ...(snap?.groups ?? []).map((g) => g.memoryBytes)),
    [snap],
  )

  const toggleProcSort = (key: ProcSortKey) => {
    if (procSort === key) setProcAsc((v) => !v)
    else {
      setProcSort(key)
      setProcAsc(key === 'name')
    }
  }

  // 6-in-1 Collector State
  const [sourceFilter, setSourceFilter] = useState<string>('all')
  const [query, setQuery] = useState('')
  const [useRegex, setUseRegex] = useState(false)
  const [activeOnly, setActiveOnly] = useState(false)
  const [sortBy, setSortBy] = useState<SortKey>('plan')
  const [sortAsc, setSortAsc] = useState(true)
  const [selectedId, setSelectedId] = useState<string>('strata.process')

  const systemPlugins = useMemo(
    () =>
      systemPluginIds.map((id) => {
        const found = state.plugins.find((item) => item.id === id)
        return (
          found ?? {
            id,
            name: id,
            plan: 0,
            kind: 'builtin',
            phase: 'stopped',
            availability: 'not_observed',
            enabled: false,
            grants: [],
            pending: [],
            pid: null,
          }
        )
      }),
    [state.plugins],
  )

  const filteredPlugins = useMemo(() => {
    let regex: RegExp | null = null
    if (useRegex && query.trim()) {
      try {
        regex = new RegExp(query.trim(), 'i')
      } catch {
        regex = null
      }
    }
    const q = query.trim().toLowerCase()
    const list = systemPlugins.filter((p) => {
      if (sourceFilter !== 'all' && p.id !== sourceFilter) return false
      if (activeOnly && p.phase !== 'running') return false
      if (q) {
        const hay = `${p.name} ${p.id} ${p.phase} ${p.availability} ${p.grants.join(' ')}`
        if (regex) return regex.test(hay)
        return hay.toLowerCase().includes(q)
      }
      return true
    })
    list.sort((a, b) => {
      const cmp =
        sortBy === 'plan'
          ? a.plan - b.plan
          : sortBy === 'name'
            ? a.name.localeCompare(b.name)
            : a.phase.localeCompare(b.phase)
      return sortAsc ? cmp : -cmp
    })
    return list
  }, [systemPlugins, sourceFilter, activeOnly, query, useRegex, sortBy, sortAsc])

  const selected = filteredPlugins.find((p) => p.id === selectedId) ?? filteredPlugins[0] ?? systemPlugins[0]

  const scope = state.onboarding.scope
  const scopeRows: [string, string[]][] = [
    [copy.rootsLabel, scope.roots],
    [copy.typesLabel, scope.fileTypes],
    [copy.processesLabel, scope.processes],
    [copy.softwareLabel, scope.software],
    [copy.registryLabel, scope.registry],
    [copy.interfacesLabel, scope.interfaces],
  ]

  return (
    <section className='flex flex-col gap-3'>
      {/* Compact Header Strip */}
      <div className='ws-page-head glass ws-card-glass' data-kind={cardKind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>
              {zh ? '全机实时进程监控与系统活动审计' : 'Live Processes & System Activity'}
            </h1>
            <Button type='button' size='sm' variant='outline' asChild>
              <Link to='/activity/shared'>{copy.sharedActivity}</Link>
            </Button>
            <Button type='button' size='sm' variant='outline' asChild>
              <Link to='/activity/dependencies'>{copy.dependencyView}</Link>
            </Button>
            <Button type='button' size='sm' variant='outline' asChild>
              <Link to='/activity/security'>{copy.securityView}</Link>
            </Button>
            {snap ? (
              <>
                <span className='ws-badge-blue'>{snap.totalProcesses} {zh ? '个进程' : 'procs'}</span>
                <span className='ws-badge-green'>{snap.groups.length} {zh ? '个软件组' : 'apps'}</span>
              </>
            ) : null}
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>
            {zh
              ? '按软件分组或逐进程实时查看 CPU%、驻留/专用内存、磁盘读写速率、线程与句柄数（纯只读采集，零注入、零驱动）'
              : 'Live per-software & per-process CPU%, working set/private RAM, disk I/O rate, threads & handles (read-only)'}
          </p>
        </div>
        <div className='flex flex-wrap items-center gap-1.5 shrink-0'>
          <Button
            type='button'
            size='sm'
            variant={autoRefresh ? 'default' : 'outline'}
            onClick={() => setAutoRefresh((v) => !v)}
          >
            {autoRefresh ? <Pause className='size-3.5' /> : <Play className='size-3.5' />}
            {autoRefresh ? (zh ? '2s 实时刷新中' : 'Live 2s') : (zh ? '已暂停刷新' : 'Paused')}
          </Button>
          <Button type='button' size='sm' variant='outline' disabled={procBusy} onClick={() => void fetchProcesses()}>
            <RefreshCw className='size-3.5' />
            {zh ? '刷新' : 'Refresh'}
          </Button>
          <Button
            type='button'
            size='sm'
            variant='outline'
            disabled={!snap}
            onClick={() => {
              if (!snap) return
              const csv = toCsv(
                [
                  'pid',
                  'parentPid',
                  'parentName',
                  'name',
                  'category',
                  'arch',
                  'sessionId',
                  'integrity',
                  'elevated',
                  'pathZone',
                  'auditFlags',
                  'cpuPct',
                  'kernelCpuMs',
                  'userCpuMs',
                  'memoryBytes',
                  'privateBytes',
                  'peakMemoryBytes',
                  'pageFaults',
                  'threads',
                  'handles',
                  'readBps',
                  'writeBps',
                  'readBytes',
                  'writeBytes',
                  'ioOps',
                  'uptimeSec',
                  'access',
                  'path',
                ],
                snap.processes.map((p) => [
                  p.pid,
                  p.parentPid,
                  p.parentName ?? '',
                  p.name,
                  p.category,
                  p.arch ?? '',
                  p.sessionId ?? '',
                  p.integrity ?? '',
                  p.elevated ?? '',
                  p.pathZone ?? '',
                  (p.auditFlags ?? []).join('|'),
                  p.cpuPct ?? '',
                  p.kernelCpuMs ?? '',
                  p.userCpuMs ?? '',
                  p.memoryBytes ?? '',
                  p.privateBytes ?? '',
                  p.peakMemoryBytes ?? '',
                  p.pageFaults ?? '',
                  p.threads,
                  p.handles ?? '',
                  p.readBps ?? '',
                  p.writeBps ?? '',
                  p.readBytes ?? '',
                  p.writeBytes ?? '',
                  p.ioOps ?? '',
                  p.uptimeSec ?? '',
                  p.access,
                  p.path ?? '',
                ]),
              )
              downloadExport('winstrata-forensic-processes.csv', csv, 'text/csv;charset=utf-8')
            }}
          >
            <Download className='size-3.5' />
            {zh ? '导出取证 CSV' : 'Export Forensic CSV'}
          </Button>
        </div>
      </div>

      {/* Live Process KPI Summary Strip (Developer & Security Auditor Telemetry) */}
      <div className='grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-6'>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '总进程 / 软件组' : 'Processes / Apps'}</span>
          <strong className='text-base ws-num' style={{ color: '#2563eb' }}>
            {snap ? `${snap.totalProcesses} · ${snap.groups.length}` : '—'}
          </strong>
          <span className='text-[10px] text-muted-foreground'>
            {snap ? `${snap.logicalCpus}C · S0 ${snap.session0Count ?? 0}` : '—'}
          </span>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '可观测 CPU 合计' : 'Observed CPU'}</span>
          <strong className='text-base ws-num' style={{ color: '#10b981' }}>
            {snap?.sampledCpuPct != null ? `${snap.sampledCpuPct.toFixed(1)}%` : (zh ? '采样中…' : 'Sampling…')}
          </strong>
          <span className='text-[10px] text-muted-foreground'>
            {snap?.elapsedMs != null ? `${zh ? '采样间隔' : 'Interval'} ${snap.elapsedMs} ms` : (zh ? '建立基线' : 'Baseline')}
          </span>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '进程工作集总计' : 'Working Set Sum'}</span>
          <strong className='text-base ws-num' style={{ color: '#7c3aed' }}>
            {snap ? formatBytes(snap.totalMemoryBytes) : '—'}
          </strong>
          <span className='text-[10px] text-muted-foreground'>
            {snap ? `WOW64 32-bit: ${snap.wow64Count ?? 0}` : '—'}
          </span>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '总线程 / 句柄' : 'Threads / Handles'}</span>
          <strong className='text-sm ws-num'>
            {snap ? `${snap.totalThreads.toLocaleString()} / ${snap.totalHandles.toLocaleString()}` : '—'}
          </strong>
          <span className='text-[10px] text-muted-foreground'>
            {zh ? '句柄泄漏快速排查' : 'Handle leak telemetry'}
          </span>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '提权 / 受保护进程' : 'Elevated / Protected'}</span>
          <strong className='text-base ws-num' style={{ color: '#f59e0b' }}>
            {snap ? `${snap.elevatedCount ?? 0} / ${snap.restrictedCount}` : '—'}
          </strong>
          <span className='text-[10px] text-muted-foreground'>
            {zh ? '完整性与令牌审计' : 'Token & integrity audit'}
          </span>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '客观审计关注项' : 'Audit Flags'}</span>
          <strong className='text-base ws-num' style={{ color: (snap?.flaggedCount ?? 0) > 0 ? '#ef4444' : '#10b981' }}>
            {snap ? (snap.flaggedCount ?? 0) : '—'}
          </strong>
          <span className='text-[10px] text-muted-foreground'>
            {zh ? 'Temp执行/高句柄/提权' : 'Temp exec / Handles / Elev'}
          </span>
        </div>
      </div>

      {/* Main Live Task-Manager-Grade Process & Software Card */}
      <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
        <CardHeader className='pb-0'>
          <div className='flex flex-wrap items-center justify-between gap-2'>
            <div>
              <CardTitle className='text-base'>
                {viewMode === 'groups'
                  ? (zh ? '按软件分组实时资源占用（点击任意软件展开子进程）' : 'Live Resource Usage by Software (Click row to expand PIDs)')
                  : (zh ? '全机活跃进程明细表（点击任意行查看完整路径与 I/O）' : 'All Live Processes Detail Table')}
              </CardTitle>
              <CardDescription className='text-xs'>
                {procError
                  ? procError
                  : zh
                    ? `展示 Top ${viewMode === 'groups' ? filteredGroups.length : filteredProcesses.length} 项 · 首次采样建立基线，2 秒后呈现实时 CPU% 与磁盘吞吐速率`
                    : `Showing ${viewMode === 'groups' ? filteredGroups.length : filteredProcesses.length} rows · Live CPU% and disk throughput appear after the 2nd sample`}
              </CardDescription>
            </div>
            <div className='ws-seg'>
              <button
                type='button'
                className={`ws-seg-btn${viewMode === 'groups' ? ' active' : ''}`}
                onClick={() => setViewMode('groups')}
              >
                {zh ? '按软件分组' : 'By Software'}
              </button>
              <button
                type='button'
                className={`ws-seg-btn${viewMode === 'flat' ? ' active' : ''}`}
                onClick={() => setViewMode('flat')}
              >
                {zh ? '全部进程明细' : 'All Processes'}
              </button>
            </div>
          </div>
        </CardHeader>

        <CardContent className='flex flex-col gap-3'>
          {/* Search + Category + Sort Controls */}
          <div className='flex flex-wrap items-center gap-2 rounded-xl border border-border/60 p-2.5 bg-background/25'>
            <Input
              className='max-w-xs h-8 text-xs'
              value={procQuery}
              onChange={(e) => setProcQuery(e.target.value)}
              placeholder={zh ? '搜索软件名 / 进程名 / PID / 路径...' : 'Search app / process / PID / path...'}
            />
            <Button
              type='button'
              size='sm'
              variant={procRegex ? 'default' : 'outline'}
              onClick={() => setProcRegex((v) => !v)}
            >
              {zh ? '正则 .*' : 'Regex .*'}
            </Button>

            <div className='ws-seg'>
              {(
                [
                  ['all', zh ? '全部' : 'All'],
                  ['app', zh ? '应用' : 'App'],
                  ['browser', zh ? '浏览器' : 'Browser'],
                  ['dev', zh ? '开发' : 'Dev'],
                  ['system', zh ? '系统' : 'System'],
                  ['winstrata', 'WinStrata'],
                ] as const
              ).map(([cat, label]) => (
                <button
                  key={cat}
                  type='button'
                  className={`ws-seg-btn${catFilter === cat ? ' active' : ''}`}
                  onClick={() => setCatFilter(cat)}
                >
                  {label}
                </button>
              ))}
            </div>

            <div className='ws-seg'>
              {(
                [
                  ['all', zh ? '全部姿态' : 'All Posture'],
                  ['flagged', zh ? `审计关注 (${snap?.flaggedCount ?? 0})` : `Flagged (${snap?.flaggedCount ?? 0})`],
                  ['elevated', zh ? `已提权 (${snap?.elevatedCount ?? 0})` : `Elevated (${snap?.elevatedCount ?? 0})`],
                  ['temp_exec', zh ? 'Temp/下载目录' : 'Temp Exec'],
                  ['wow64', zh ? `32位 WOW64 (${snap?.wow64Count ?? 0})` : `WOW64 (${snap?.wow64Count ?? 0})`],
                ] as const
              ).map(([af, label]) => (
                <button
                  key={af}
                  type='button'
                  className={`ws-seg-btn${auditFilter === af ? ' active' : ''}`}
                  onClick={() => setAuditFilter(af)}
                >
                  {label}
                </button>
              ))}
            </div>

            <div className='ms-auto flex flex-wrap items-center gap-1'>
              <span className='text-xs text-muted-foreground'>{zh ? '排序:' : 'Sort:'}</span>
              {(
                [
                  ['cpu', 'CPU'],
                  ['memory', zh ? '内存' : 'RAM'],
                  ['disk', zh ? '磁盘' : 'Disk'],
                  ['handles', zh ? '句柄' : 'Handles'],
                  ['ioOps', 'IOPS'],
                  ['threads', zh ? '线程' : 'Threads'],
                  ['name', zh ? '名称' : 'Name'],
                ] as const
              ).map(([k, label]) => (
                <Button
                  key={k}
                  type='button'
                  size='sm'
                  variant={procSort === k ? 'default' : 'outline'}
                  onClick={() => toggleProcSort(k)}
                >
                  {label}
                  {procSort === k ? (procAsc ? ' ↑' : ' ↓') : ''}
                </Button>
              ))}
            </div>
          </div>

          {/* Grouped by Software View */}
          {viewMode === 'groups' ? (
            <div className='ws-scroll-x'>
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{zh ? '软件 / 进程组' : 'Software / Group'}</TableHead>
                    <TableHead>{zh ? '分类与安全姿态' : 'Category & Security'}</TableHead>
                    <TableHead>{zh ? 'CPU 占用' : 'CPU'}</TableHead>
                    <TableHead>{zh ? '内存占用 (工作集 / 峰值)' : 'Memory (WS / Peak)'}</TableHead>
                    <TableHead>{zh ? '实时磁盘 读 / 写' : 'Live Disk R / W'}</TableHead>
                    <TableHead>{zh ? '线程 / 句柄 / 运行时长' : 'T / H / Uptime'}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {filteredGroups.slice(0, 60).map((g) => {
                    const isOpen = expandedKey === g.key
                    const meta = categoryMeta(g.category, zh)
                    const zone = pathZoneMeta(g.pathZone, zh)
                    const flags = g.auditFlags ?? []
                    const memShare = Math.max(2, Math.min(100, Math.round((g.memoryBytes / maxGroupMem) * 100)))
                    const cpuVal = g.cpuPct
                    const cpuHigh = cpuVal != null && cpuVal >= 15
                    const children = isOpen ? (processesByGroup.get(g.key) ?? []) : []
                    return (
                      <Fragment key={g.key}>
                        <TableRow
                          className='cursor-pointer'
                          onClick={() => setExpandedKey((prev) => (prev === g.key ? null : g.key))}
                        >
                          <TableCell className='font-medium text-xs'>
                            <div className='flex items-center gap-2'>
                              <span className='text-muted-foreground'>{isOpen ? '▾' : '▸'}</span>
                              <span className='ws-mono font-semibold'>{g.name}</span>
                              <Badge variant='secondary' className='text-[10px] px-1.5 py-0'>
                                {g.count}
                              </Badge>
                              {g.archSummary === 'wow64-x86' ? (
                                <span className='ws-badge-purple text-[9.5px] py-0 px-1.5'>32-bit</span>
                              ) : null}
                            </div>
                          </TableCell>
                          <TableCell>
                            <div className='flex flex-wrap items-center gap-1'>
                              <span
                                className='inline-flex items-center rounded-full px-2 py-0.5 text-[10.5px] font-semibold'
                                style={{ color: meta.color, background: meta.bg }}
                              >
                                {meta.label}
                              </span>
                              <span className={`${zone.cls} text-[9.5px] py-0 px-1.5`}>{zone.label}</span>
                              {(g.elevatedCount ?? 0) > 0 ? (
                                <span className='ws-badge-red text-[9.5px] py-0 px-1.5'>
                                  {zh ? `提权×${g.elevatedCount}` : `Elev×${g.elevatedCount}`}
                                </span>
                              ) : null}
                              {(g.flaggedCount ?? 0) > 0 ? (
                                <span className='ws-badge-amber text-[9.5px] py-0 px-1.5'>
                                  <ShieldAlert className='size-2.5' />
                                  {g.flaggedCount}
                                </span>
                              ) : null}
                            </div>
                          </TableCell>
                          <TableCell className='ws-num text-xs'>
                            <span className={cpuHigh ? 'ws-badge-red' : cpuVal != null && cpuVal >= 3 ? 'ws-badge-blue' : 'text-muted-foreground'}>
                              {cpuVal != null ? `${cpuVal.toFixed(1)}%` : '—'}
                            </span>
                          </TableCell>
                          <TableCell className='w-56'>
                            <div className='flex items-center gap-2'>
                              <span className='ws-mono text-xs w-20 shrink-0'>{formatBytes(g.memoryBytes)}</span>
                              <div className='ws-anim-bar flex-1' style={{ height: 6 }}>
                                <div
                                  className='ws-anim-bar-fill'
                                  style={{
                                    width: `${memShare}%`,
                                    background:
                                      memShare > 80
                                        ? 'linear-gradient(90deg,#f59e0b,#ef4444)'
                                        : 'linear-gradient(90deg,#10b981,#2563eb)',
                                  }}
                                />
                              </div>
                            </div>
                          </TableCell>
                          <TableCell className='ws-mono text-[11px] text-muted-foreground'>
                            {g.readBps > 0 || g.writeBps > 0
                              ? `${formatRate(g.readBps)} · ${formatRate(g.writeBps)}`
                              : '0 B/s'}
                          </TableCell>
                          <TableCell className='ws-mono text-xs text-muted-foreground'>
                            {g.threads} / {g.handles} · {formatUptime(g.oldestUptimeSec, zh)}
                          </TableCell>
                        </TableRow>
                        {isOpen ? (
                          <TableRow>
                            <TableCell colSpan={6} className='pt-0 pb-3'>
                              <div className='ws-inline-detail-box flex flex-col gap-2.5 text-xs'>
                                <div className='flex flex-wrap items-center justify-between gap-2'>
                                  <span className='text-muted-foreground min-w-0'>
                                    {zh ? '可执行映像路径' : 'Image Path'}:{' '}
                                    <strong className='ws-mono text-foreground break-all'>
                                      {g.samplePath ?? (zh ? '系统受限进程（普通权限不可读路径）' : 'Restricted under ordinary privileges')}
                                    </strong>
                                  </span>
                                  <div className='flex items-center gap-1.5 shrink-0'>
                                    {g.samplePath ? (
                                      <Button
                                        type='button'
                                        size='sm'
                                        variant='outline'
                                        className='h-7 text-[11px]'
                                        onClick={(e) => {
                                          e.stopPropagation()
                                          copyText(`gpath-${g.key}`, g.samplePath ?? '')
                                        }}
                                      >
                                        {copiedId === `gpath-${g.key}` ? <Check className='size-3' /> : <Copy className='size-3' />}
                                        {copiedId === `gpath-${g.key}` ? (zh ? '已复制路径' : 'Copied') : (zh ? '复制路径' : 'Copy Path')}
                                      </Button>
                                    ) : null}
                                    <Button
                                      type='button'
                                      size='sm'
                                      variant='outline'
                                      className='h-7 text-[11px]'
                                      onClick={(e) => {
                                        e.stopPropagation()
                                        copyText(`gjson-${g.key}`, JSON.stringify({ group: g, processes: children }, null, 2))
                                      }}
                                    >
                                      {copiedId === `gjson-${g.key}` ? <Check className='size-3' /> : <Copy className='size-3' />}
                                      {copiedId === `gjson-${g.key}` ? (zh ? '已复制 JSON' : 'Copied JSON') : (zh ? '复制取证 JSON' : 'Copy Forensic JSON')}
                                    </Button>
                                  </div>
                                </div>

                                <div className='ws-forensic-grid'>
                                  <div className='ws-forensic-card'>
                                    <span>{zh ? '内存明细 (工作集 / 专用 / 峰值)' : 'Memory (WS / Private / Peak)'}</span>
                                    <strong className='ws-mono'>
                                      {formatBytes(g.memoryBytes)} / {formatBytes(g.privateBytes)} / {formatBytes(g.peakMemoryBytes)}
                                    </strong>
                                  </div>
                                  <div className='ws-forensic-card'>
                                    <span>{zh ? '累计 CPU 时间 (内核态 / 用户态)' : 'CPU Time (Kernel / User)'}</span>
                                    <strong className='ws-mono'>
                                      K {formatCpuMs(g.kernelCpuMs)} · U {formatCpuMs(g.userCpuMs)}
                                    </strong>
                                  </div>
                                  <div className='ws-forensic-card'>
                                    <span>{zh ? '累计磁盘 I/O (读 / 写 / 操作数)' : 'Cumulative I/O (R / W / Ops)'}</span>
                                    <strong className='ws-mono'>
                                      {formatBytes(g.readBytes)} / {formatBytes(g.writeBytes)} · {(g.totalIoOps ?? 0).toLocaleString()} ops
                                    </strong>
                                  </div>
                                  <div className='ws-forensic-card'>
                                    <span>{zh ? '架构 / 路径区 / 最长运行' : 'Arch / Path Zone / Oldest Uptime'}</span>
                                    <strong className='ws-mono'>
                                      {g.archSummary ?? 'unknown'} · {zone.label} · {formatUptime(g.oldestUptimeSec, zh)}
                                    </strong>
                                  </div>
                                </div>

                                {flags.length > 0 ? (
                                  <div className='flex flex-wrap items-center gap-1.5'>
                                    <span className='text-[11px] text-muted-foreground'>{zh ? '客观审计特征:' : 'Objective Audit Flags:'}</span>
                                    {flags.map((flag) => {
                                      const fm = auditFlagLabel(flag, zh)
                                      return (
                                        <span key={flag} className={fm.cls}>
                                          {fm.label}
                                        </span>
                                      )
                                    })}
                                  </div>
                                ) : null}

                                {children.length > 0 ? (
                                  <div className='grid grid-cols-1 gap-1.5 sm:grid-cols-2 lg:grid-cols-3'>
                                    {children.slice(0, 18).map((c) => {
                                      const im = integrityMeta(c.integrity, c.elevated, zh)
                                      return (
                                        <div key={c.pid} className='ws-forensic-card'>
                                          <div className='flex items-center justify-between gap-1'>
                                            <span className='ws-mono font-semibold text-foreground'>
                                              PID {c.pid} ← {c.parentName ? `${c.parentName}(${c.parentPid})` : `PPID ${c.parentPid}`}
                                            </span>
                                            <span className={`${im.cls} text-[9px] py-0 px-1.5`}>{im.label}</span>
                                          </div>
                                          <strong className='ws-mono text-[11px]'>
                                            CPU {c.cpuPct != null ? `${c.cpuPct.toFixed(1)}%` : '—'} · WS {formatBytes(c.memoryBytes)} · {c.threads}T/{c.handles ?? '—'}H
                                          </strong>
                                          <span className='ws-mono text-[10px]'>
                                            S{c.sessionId ?? '?'} · {c.arch ?? '?'} · K {formatCpuMs(c.kernelCpuMs)} / U {formatCpuMs(c.userCpuMs)} · {formatUptime(c.uptimeSec, zh)}
                                          </span>
                                        </div>
                                      )
                                    })}
                                  </div>
                                ) : null}
                              </div>
                            </TableCell>
                          </TableRow>
                        ) : null}
                      </Fragment>
                    )
                  })}
                </TableBody>
              </Table>
            </div>
          ) : (
            /* Flat All-Processes View */
            <div className='ws-scroll-x'>
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>PID / Arch</TableHead>
                    <TableHead>{zh ? '进程 ← 父进程 (PPID)' : 'Process ← Parent'}</TableHead>
                    <TableHead>{zh ? '完整性 / 路径区 / 审计' : 'Integrity / Zone / Flags'}</TableHead>
                    <TableHead>CPU</TableHead>
                    <TableHead>{zh ? '工作集 / 峰值' : 'WS / Peak'}</TableHead>
                    <TableHead>{zh ? '实时读 / 写' : 'Disk R/W'}</TableHead>
                    <TableHead>{zh ? '线程 / 句柄 / 会话' : 'T / H / Sess'}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {filteredProcesses.slice(0, 100).map((p) => {
                    const isOpen = expandedPid === p.pid
                    const im = integrityMeta(p.integrity, p.elevated, zh)
                    const zm = pathZoneMeta(p.pathZone, zh)
                    const flags = p.auditFlags ?? []
                    return (
                      <Fragment key={p.pid}>
                        <TableRow
                          className='cursor-pointer'
                          onClick={() => setExpandedPid((prev) => (prev === p.pid ? null : p.pid))}
                        >
                          <TableCell className='ws-mono text-xs text-muted-foreground whitespace-nowrap'>
                            {p.pid}
                            {p.arch && p.arch !== 'unknown' ? (
                              <span className='ms-1 text-[10px] opacity-75'>({p.arch === 'wow64-x86' ? 'x86' : p.arch})</span>
                            ) : null}
                          </TableCell>
                          <TableCell className='ws-mono text-xs'>
                            <div className='font-semibold'>
                              {isOpen ? '▾ ' : '▸ '}
                              {p.name}
                            </div>
                            <div className='text-[10px] text-muted-foreground'>
                              ← {p.parentName ?? 'pid'} ({p.parentPid})
                            </div>
                          </TableCell>
                          <TableCell>
                            <div className='flex flex-wrap items-center gap-1'>
                              <span className={`${im.cls} text-[9.5px] py-0 px-1.5`}>{im.label}</span>
                              <span className={`${zm.cls} text-[9.5px] py-0 px-1.5`}>{zm.label}</span>
                              {flags.length > 0 ? (
                                <span className='ws-badge-amber text-[9.5px] py-0 px-1.5'>
                                  <ShieldAlert className='size-2.5' />
                                  {flags.length}
                                </span>
                              ) : null}
                            </div>
                          </TableCell>
                          <TableCell className='ws-num text-xs'>
                            {p.cpuPct != null ? `${p.cpuPct.toFixed(1)}%` : '—'}
                          </TableCell>
                          <TableCell className='ws-mono text-xs'>
                            <div>{p.memoryBytes != null ? formatBytes(p.memoryBytes) : (zh ? '受限' : 'Restricted')}</div>
                            {p.peakMemoryBytes != null ? (
                              <div className='text-[10px] text-muted-foreground'>
                                {zh ? '峰' : 'Pk'} {formatBytes(p.peakMemoryBytes)}
                              </div>
                            ) : null}
                          </TableCell>
                          <TableCell className='ws-mono text-[11px] text-muted-foreground'>
                            {p.readBps != null || p.writeBps != null
                              ? `${formatRate(p.readBps)} · ${formatRate(p.writeBps)}`
                              : '—'}
                          </TableCell>
                          <TableCell className='ws-mono text-xs text-muted-foreground whitespace-nowrap'>
                            {p.threads} / {p.handles ?? '—'} · S{p.sessionId ?? '?'}
                          </TableCell>
                        </TableRow>
                        {isOpen ? (
                          <TableRow>
                            <TableCell colSpan={7} className='pt-0 pb-3'>
                              <div className='ws-inline-detail-box flex flex-col gap-2 text-xs'>
                                <div className='flex flex-wrap items-center justify-between gap-2'>
                                  <span className='ws-mono break-all'>
                                    {p.path ?? (zh ? '系统受限进程（普通权限无法打开句柄）' : 'Protected process (restricted under ordinary privileges)')}
                                  </span>
                                  <div className='flex items-center gap-1.5 shrink-0'>
                                    {p.path ? (
                                      <Button
                                        type='button'
                                        size='sm'
                                        variant='outline'
                                        className='h-7 text-[11px]'
                                        onClick={(e) => {
                                          e.stopPropagation()
                                          copyText(`ppath-${p.pid}`, p.path ?? '')
                                        }}
                                      >
                                        {copiedId === `ppath-${p.pid}` ? <Check className='size-3' /> : <Copy className='size-3' />}
                                        {copiedId === `ppath-${p.pid}` ? (zh ? '已复制路径' : 'Copied') : (zh ? '复制路径' : 'Copy Path')}
                                      </Button>
                                    ) : null}
                                    <Button
                                      type='button'
                                      size='sm'
                                      variant='outline'
                                      className='h-7 text-[11px]'
                                      onClick={(e) => {
                                        e.stopPropagation()
                                        copyText(`pjson-${p.pid}`, JSON.stringify(p, null, 2))
                                      }}
                                    >
                                      {copiedId === `pjson-${p.pid}` ? <Check className='size-3' /> : <Copy className='size-3' />}
                                      {copiedId === `pjson-${p.pid}` ? (zh ? '已复制 JSON' : 'Copied JSON') : (zh ? '复制取证 JSON' : 'Copy Forensic JSON')}
                                    </Button>
                                  </div>
                                </div>

                                <div className='ws-forensic-grid'>
                                  <div className='ws-forensic-card'>
                                    <span>{zh ? '进程谱系与会话' : 'Lineage & Session'}</span>
                                    <strong className='ws-mono'>
                                      PID {p.pid} ← {p.parentName ?? '?'} ({p.parentPid}) · Session {p.sessionId ?? '?'}
                                    </strong>
                                  </div>
                                  <div className='ws-forensic-card'>
                                    <span>{zh ? '内核态 / 用户态 CPU 与运行时长' : 'Kernel/User CPU & Uptime'}</span>
                                    <strong className='ws-mono'>
                                      K {formatCpuMs(p.kernelCpuMs)} · U {formatCpuMs(p.userCpuMs)} · {formatUptime(p.uptimeSec, zh)}
                                    </strong>
                                  </div>
                                  <div className='ws-forensic-card'>
                                    <span>{zh ? '专用内存 / 缺页中断 / 峰值' : 'Private / Page Faults / Peak'}</span>
                                    <strong className='ws-mono'>
                                      {formatBytes(p.privateBytes)} · PF {(p.pageFaults ?? 0).toLocaleString()} · {formatBytes(p.peakMemoryBytes)}
                                    </strong>
                                  </div>
                                  <div className='ws-forensic-card'>
                                    <span>{zh ? '累计读 / 写 / I/O 次数 / 访问级别' : 'Total R/W / I/O Ops / Access'}</span>
                                    <strong className='ws-mono'>
                                      {formatBytes(p.readBytes)} / {formatBytes(p.writeBytes)} · {(p.ioOps ?? 0).toLocaleString()} · {p.access}
                                    </strong>
                                  </div>
                                </div>

                                {flags.length > 0 ? (
                                  <div className='flex flex-wrap items-center gap-1.5'>
                                    <span className='text-[11px] text-muted-foreground'>{zh ? '客观审计特征:' : 'Objective Audit Flags:'}</span>
                                    {flags.map((flag) => {
                                      const fm = auditFlagLabel(flag, zh)
                                      return (
                                        <span key={flag} className={fm.cls}>
                                          {fm.label}
                                        </span>
                                      )
                                    })}
                                  </div>
                                ) : null}
                              </div>
                            </TableCell>
                          </TableRow>
                        ) : null}
                      </Fragment>
                    )
                  })}
                </TableBody>
              </Table>
            </div>
          )}
        </CardContent>
      </Card>

      {/* Left 6-in-1 Audit Source List + Right Master-Detail */}
      <div className='ws-grid-activity'>
        <Card className='glass ws-card-glass py-3 gap-2' data-kind={cardKind}>
          <CardHeader className='px-3 pb-1'>
            <CardTitle className='text-xs uppercase tracking-wide text-muted-foreground'>
              {zh ? '6 合 1 审计采集源' : '6-in-1 Audit Sources'}
            </CardTitle>
          </CardHeader>
          <CardContent className='px-2 flex flex-col gap-1'>
            <Button
              type='button'
              size='sm'
              variant={sourceFilter === 'all' ? 'default' : 'ghost'}
              className='justify-between'
              onClick={() => setSourceFilter('all')}
            >
              <span>{zh ? '全部来源' : 'All Sources'}</span>
              <Badge variant='secondary' className='text-[10px]'>{systemPlugins.length}</Badge>
            </Button>
            {systemPlugins.map((p) => (
              <Button
                key={p.id}
                type='button'
                size='sm'
                variant={sourceFilter === p.id ? 'default' : 'ghost'}
                className='justify-between text-xs'
                onClick={() => {
                  setSourceFilter(p.id)
                  setSelectedId(p.id)
                }}
              >
                <span className='truncate'>{p.name}</span>
                <span className={`ws-dot ${p.phase === 'running' ? 'bg-emerald-500' : 'bg-slate-400'}`} />
              </Button>
            ))}
          </CardContent>
        </Card>

        <div className='flex flex-col gap-3 min-w-0'>
          <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
            <CardHeader className='pb-0'>
              <div className='flex flex-wrap items-center justify-between gap-2'>
                <div>
                  <CardTitle className='text-base'>{copy.activityCollectorsTitle}</CardTitle>
                  <CardDescription className='text-xs'>
                    {copy.collectors}: {state.collectors || copy.none} · {copy.run}: {state.run || copy.stopped}
                  </CardDescription>
                </div>
                <div className='flex gap-1.5'>
                  <Button
                    type='button'
                    size='sm'
                    variant='outline'
                    onClick={() => {
                      const csv = toCsv(
                        ['id', 'name', 'plan', 'availability', 'phase', 'enabled', 'pid'],
                        systemPlugins.map((p) => [p.id, p.name, p.plan, p.availability, p.phase, p.enabled, p.pid]),
                      )
                      downloadExport('winstrata-activity-status.csv', csv, 'text/csv;charset=utf-8')
                    }}
                  >
                    <Download className='size-3.5' />
                    {copy.activityExportCsv}
                  </Button>
                  <Button
                    type='button'
                    size='sm'
                    variant='outline'
                    onClick={() =>
                      downloadExport(
                        'winstrata-activity-scope.json',
                        JSON.stringify({ plugins: systemPlugins, scope, collectors: state.collectors }, null, 2),
                        'application/json',
                      )
                    }
                  >
                    <Download className='size-3.5' />
                    {copy.activityExportJson}
                  </Button>
                </div>
              </div>
            </CardHeader>
            <CardContent className='flex flex-col gap-3'>
              <div className='flex flex-wrap items-center gap-2 rounded-xl border border-border/60 p-2.5 bg-background/25'>
                <Input
                  className='max-w-xs h-8 text-xs'
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={zh ? '搜索源名称 / ID / 权限 / 状态...' : 'Search source / ID / grants...'}
                />
                <Button
                  type='button'
                  size='sm'
                  variant={useRegex ? 'default' : 'outline'}
                  onClick={() => setUseRegex((v) => !v)}
                >
                  {zh ? '正则 .*' : 'Regex .*'}
                </Button>
                <Button
                  type='button'
                  size='sm'
                  variant={activeOnly ? 'default' : 'outline'}
                  onClick={() => setActiveOnly((v) => !v)}
                >
                  {zh ? '仅运行中' : 'Running Only'}
                </Button>
                <div className='ms-auto flex flex-wrap items-center gap-1'>
                  <span className='text-xs text-muted-foreground'>{zh ? '排序:' : 'Sort:'}</span>
                  {(['plan', 'name', 'phase'] as const).map((k) => (
                    <Button
                      key={k}
                      type='button'
                      size='sm'
                      variant={sortBy === k ? 'default' : 'outline'}
                      onClick={() => {
                        if (sortBy === k) setSortAsc((v) => !v)
                        else {
                          setSortBy(k)
                          setSortAsc(true)
                        }
                      }}
                    >
                      {k === 'plan' ? (zh ? '计划号' : 'Plan') : k === 'name' ? (zh ? '名称' : 'Name') : zh ? '阶段' : 'Phase'}
                      {sortBy === k ? (sortAsc ? ' ↑' : ' ↓') : ''}
                    </Button>
                  ))}
                </div>
              </div>

              <div className='ws-grid-2col items-start'>
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead>{copy.pluginsColName}</TableHead>
                      <TableHead>{copy.pluginsColId}</TableHead>
                      <TableHead>{copy.pluginsColPlan}</TableHead>
                      <TableHead>{copy.pluginsColState}</TableHead>
                      <TableHead>{copy.pluginsColPhase}</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {filteredPlugins.map((plugin) => (
                      <TableRow
                        key={plugin.id}
                        className={selected?.id === plugin.id ? 'bg-primary/10 cursor-pointer' : 'cursor-pointer'}
                        onClick={() => setSelectedId(plugin.id)}
                      >
                        <TableCell className='font-medium'>{plugin.name}</TableCell>
                        <TableCell className='ws-mono text-xs'>{plugin.id}</TableCell>
                        <TableCell className='ws-mono text-xs'>{plugin.plan || '-'}</TableCell>
                        <TableCell>
                          <Badge variant={plugin.availability === 'ready' ? 'default' : 'outline'}>
                            {plugin.availability}
                          </Badge>
                        </TableCell>
                        <TableCell className='ws-mono text-xs'>
                          {plugin.phase}
                          {plugin.pid ? ` (${plugin.pid})` : ''}
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>

                {selected ? (
                  <div className='rounded-xl border border-border/60 p-3 flex flex-col gap-2 bg-background/30'>
                    <div className='flex items-center justify-between gap-2'>
                      <span className='font-semibold text-sm'>{selected.name}</span>
                      <Badge variant={selected.phase === 'running' ? 'default' : 'secondary'}>{selected.phase}</Badge>
                    </div>
                    <div className='ws-mono text-xs text-muted-foreground'>{selected.id} · Plan {selected.plan || '-'}</div>
                    <div className='text-xs'>
                      <span className='text-muted-foreground'>{copy.pluginsColState}: </span>
                      <strong>{selected.availability}</strong>
                    </div>
                    <div className='text-xs'>
                      <span className='text-muted-foreground'>PID: </span>
                      <span className='ws-mono'>{selected.pid ?? copy.none}</span>
                    </div>
                    <div className='text-xs'>
                      <div className='text-muted-foreground mb-1'>{copy.pluginsColGrants}:</div>
                      <div className='flex flex-wrap gap-1'>
                        {selected.grants.length > 0 ? (
                          selected.grants.map((g) => (
                            <Badge key={g} variant='outline' className='ws-mono text-[10px]'>{g}</Badge>
                          ))
                        ) : (
                          <span className='text-muted-foreground'>{copy.none}</span>
                        )}
                      </div>
                    </div>
                  </div>
                ) : null}
              </div>
            </CardContent>
          </Card>

          <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
            <CardHeader className='pb-0'>
              <CardTitle className='text-base'>{copy.activityScopeTitle}</CardTitle>
              <CardDescription className='text-xs'>
                {copy.watchProcesses}: {scope.watchProcesses ? copy.yes : copy.no}
              </CardDescription>
            </CardHeader>
            <CardContent className='grid grid-cols-1 gap-3 md:grid-cols-2'>
              {scopeRows.map(([label, items]) => (
                <div key={label} className='rounded-lg border border-border/60 p-3'>
                  <div className='mb-1.5 text-xs font-semibold text-muted-foreground'>{label}</div>
                  {items.length === 0 ? (
                    <div className='text-xs text-muted-foreground'>{copy.none}</div>
                  ) : (
                    <div className='flex flex-wrap gap-1.5'>
                      {items.map((item) => (
                        <Badge key={item} variant='outline' className='ws-mono text-xs break-all whitespace-normal max-w-full'>
                          {item}
                        </Badge>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </CardContent>
          </Card>
        </div>
      </div>
    </section>
  )
}
