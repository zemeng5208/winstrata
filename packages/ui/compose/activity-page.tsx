import { Fragment, useCallback, useEffect, useMemo, useState } from 'react'
import { Download, Pause, Play, RefreshCw } from 'lucide-react'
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
import { downloadExport, formatBytes, postCommand, toCsv } from './api'
import { copyFor, resolveLanguage } from './copy'
import { useHost } from './shell'

const systemPluginIds = [
  'strata.process',
  'strata.services',
  'strata.startup',
  'strata.trace',
  'strata.registry',
  'strata.env',
] as const

type SortKey = 'plan' | 'name' | 'phase'
type ProcSortKey = 'cpu' | 'memory' | 'disk' | 'threads' | 'name'
type CategoryFilter = 'all' | 'app' | 'browser' | 'dev' | 'system' | 'winstrata'

export type ProcessEntry = {
  pid: number
  parentPid: number
  name: string
  category: string
  cpuPct: number | null
  memoryBytes: number | null
  privateBytes: number | null
  threads: number
  handles: number | null
  readBytes: number | null
  writeBytes: number | null
  readBps: number | null
  writeBps: number | null
  path: string | null
  access: string
}

export type SoftwareGroup = {
  key: string
  name: string
  category: string
  count: number
  cpuPct: number | null
  memoryBytes: number
  privateBytes: number
  threads: number
  handles: number
  readBps: number
  writeBps: number
  readBytes: number
  writeBytes: number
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
  groups: SoftwareGroup[]
  processes: ProcessEntry[]
}

function formatRate(bps: number | null | undefined): string {
  if (bps == null || !Number.isFinite(bps)) return '—'
  if (bps === 0) return '0 B/s'
  return `${formatBytes(bps)}/s`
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
  const [procQuery, setProcQuery] = useState('')
  const [procRegex, setProcRegex] = useState(false)
  const [procSort, setProcSort] = useState<ProcSortKey>('memory')
  const [procAsc, setProcAsc] = useState(false)
  const [expandedKey, setExpandedKey] = useState<string | null>(null)
  const [expandedPid, setExpandedPid] = useState<number | null>(null)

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
      if (q) {
        const hay = `${g.name} ${g.samplePath ?? ''} ${g.pids.join(' ')}`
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
      else if (procSort === 'threads') cmp = a.threads - b.threads
      else cmp = a.name.localeCompare(b.name)
      return procAsc ? cmp : -cmp
    })
    return list
  }, [snap, catFilter, procQuery, procRegex, procSort, procAsc])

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
      if (q) {
        const hay = `${p.name} ${p.pid} ${p.path ?? ''}`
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
      else if (procSort === 'threads') cmp = a.threads - b.threads
      else cmp = a.name.localeCompare(b.name)
      return procAsc ? cmp : -cmp
    })
    return list
  }, [snap, catFilter, procQuery, procRegex, procSort, procAsc])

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
                ['pid', 'parentPid', 'name', 'category', 'cpuPct', 'memoryBytes', 'privateBytes', 'threads', 'handles', 'readBps', 'writeBps', 'access', 'path'],
                snap.processes.map((p) => [p.pid, p.parentPid, p.name, p.category, p.cpuPct ?? '', p.memoryBytes ?? '', p.privateBytes ?? '', p.threads, p.handles ?? '', p.readBps ?? '', p.writeBps ?? '', p.access, p.path ?? '']),
              )
              downloadExport('winstrata-live-processes.csv', csv, 'text/csv;charset=utf-8')
            }}
          >
            <Download className='size-3.5' />
            {zh ? '导出进程 CSV' : 'Export CSV'}
          </Button>
        </div>
      </div>

      {/* Live Process KPI Summary Strip */}
      <div className='grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-6'>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '总进程 / 逻辑核' : 'Processes / CPUs'}</span>
          <strong className='text-base ws-num' style={{ color: '#2563eb' }}>
            {snap ? `${snap.totalProcesses} · ${snap.logicalCpus}C` : '—'}
          </strong>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '活跃软件组' : 'Software Groups'}</span>
          <strong className='text-base ws-num' style={{ color: '#0ea5e9' }}>
            {snap ? snap.groups.length : '—'}
          </strong>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '可观测 CPU 合计' : 'Observed CPU'}</span>
          <strong className='text-base ws-num' style={{ color: '#10b981' }}>
            {snap?.sampledCpuPct != null ? `${snap.sampledCpuPct.toFixed(1)}%` : (zh ? '采样中…' : 'Sampling…')}
          </strong>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '进程工作集总计' : 'Working Set Sum'}</span>
          <strong className='text-base ws-num' style={{ color: '#7c3aed' }}>
            {snap ? formatBytes(snap.totalMemoryBytes) : '—'}
          </strong>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '总线程 / 句柄' : 'Threads / Handles'}</span>
          <strong className='text-sm ws-num'>
            {snap ? `${snap.totalThreads.toLocaleString()} / ${snap.totalHandles.toLocaleString()}` : '—'}
          </strong>
        </div>
        <div className='ws-sub-pill p-3 glass ws-card-glass' data-kind={cardKind}>
          <span className='text-[10.5px] text-muted-foreground'>{zh ? '受系统保护进程' : 'Protected Procs'}</span>
          <strong className='text-base ws-num' style={{ color: '#f59e0b' }}>
            {snap ? snap.restrictedCount : '—'}
          </strong>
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

            <div className='ms-auto flex flex-wrap items-center gap-1'>
              <span className='text-xs text-muted-foreground'>{zh ? '排序:' : 'Sort:'}</span>
              {(
                [
                  ['cpu', 'CPU'],
                  ['memory', zh ? '内存' : 'RAM'],
                  ['disk', zh ? '磁盘' : 'Disk'],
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
                    <TableHead>{zh ? '分类' : 'Category'}</TableHead>
                    <TableHead>{zh ? 'CPU 占用' : 'CPU'}</TableHead>
                    <TableHead>{zh ? '内存占用 (工作集)' : 'Memory (Working Set)'}</TableHead>
                    <TableHead>{zh ? '实时磁盘 读 / 写' : 'Live Disk R / W'}</TableHead>
                    <TableHead>{zh ? '线程 / 句柄' : 'Threads / Handles'}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {filteredGroups.slice(0, 60).map((g) => {
                    const isOpen = expandedKey === g.key
                    const meta = categoryMeta(g.category, zh)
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
                            </div>
                          </TableCell>
                          <TableCell>
                            <span
                              className='inline-flex items-center rounded-full px-2 py-0.5 text-[10.5px] font-semibold'
                              style={{ color: meta.color, background: meta.bg }}
                            >
                              {meta.label}
                            </span>
                          </TableCell>
                          <TableCell className='ws-num text-xs'>
                            <span className={cpuHigh ? 'ws-badge-red' : cpuVal != null && cpuVal >= 3 ? 'ws-badge-blue' : 'text-muted-foreground'}>
                              {cpuVal != null ? `${cpuVal.toFixed(1)}%` : '—'}
                            </span>
                          </TableCell>
                          <TableCell className='w-52'>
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
                            {g.threads} / {g.handles}
                          </TableCell>
                        </TableRow>
                        {isOpen ? (
                          <TableRow>
                            <TableCell colSpan={6} className='pt-0 pb-3'>
                              <div className='ws-inline-detail-box flex flex-col gap-2 text-xs'>
                                <div className='flex flex-wrap items-center justify-between gap-2'>
                                  <span className='text-muted-foreground'>
                                    {zh ? '可执行路径' : 'Image Path'}:{' '}
                                    <strong className='ws-mono text-foreground break-all'>
                                      {g.samplePath ?? (zh ? '系统受限进程（普通权限不可读路径）' : 'Restricted under ordinary privileges')}
                                    </strong>
                                  </span>
                                  <span className='ws-mono text-[11px] text-muted-foreground'>
                                    {zh ? '专用内存' : 'Private'}: {formatBytes(g.privateBytes)} · {zh ? '累计读/写' : 'Total R/W'}: {formatBytes(g.readBytes)} / {formatBytes(g.writeBytes)}
                                  </span>
                                </div>
                                {children.length > 0 ? (
                                  <div className='grid grid-cols-1 gap-1.5 sm:grid-cols-2 lg:grid-cols-3'>
                                    {children.slice(0, 18).map((c) => (
                                      <div key={c.pid} className='ws-mem-pill'>
                                        <span>
                                          PID {c.pid} (PPID {c.parentPid}) · {c.threads}T
                                        </span>
                                        <strong>
                                          CPU {c.cpuPct != null ? `${c.cpuPct.toFixed(1)}%` : '—'} · {formatBytes(c.memoryBytes)}
                                        </strong>
                                      </div>
                                    ))}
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
                    <TableHead>PID</TableHead>
                    <TableHead>{zh ? '进程名' : 'Process'}</TableHead>
                    <TableHead>{zh ? '分类' : 'Type'}</TableHead>
                    <TableHead>CPU</TableHead>
                    <TableHead>{zh ? '工作集内存' : 'Memory'}</TableHead>
                    <TableHead>{zh ? '实时读 / 写' : 'Disk R/W'}</TableHead>
                    <TableHead>{zh ? '线程 / 句柄' : 'T / H'}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {filteredProcesses.slice(0, 100).map((p) => {
                    const isOpen = expandedPid === p.pid
                    const meta = categoryMeta(p.category, zh)
                    return (
                      <Fragment key={p.pid}>
                        <TableRow
                          className='cursor-pointer'
                          onClick={() => setExpandedPid((prev) => (prev === p.pid ? null : p.pid))}
                        >
                          <TableCell className='ws-mono text-xs text-muted-foreground'>{p.pid}</TableCell>
                          <TableCell className='ws-mono text-xs font-semibold'>
                            {isOpen ? '▾ ' : '▸ '}
                            {p.name}
                          </TableCell>
                          <TableCell>
                            <span
                              className='inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-semibold'
                              style={{ color: meta.color, background: meta.bg }}
                            >
                              {meta.label}
                            </span>
                          </TableCell>
                          <TableCell className='ws-num text-xs'>
                            {p.cpuPct != null ? `${p.cpuPct.toFixed(1)}%` : '—'}
                          </TableCell>
                          <TableCell className='ws-mono text-xs'>
                            {p.memoryBytes != null ? formatBytes(p.memoryBytes) : (zh ? '受限' : 'Restricted')}
                          </TableCell>
                          <TableCell className='ws-mono text-[11px] text-muted-foreground'>
                            {p.readBps != null || p.writeBps != null
                              ? `${formatRate(p.readBps)} · ${formatRate(p.writeBps)}`
                              : '—'}
                          </TableCell>
                          <TableCell className='ws-mono text-xs text-muted-foreground'>
                            {p.threads} / {p.handles ?? '—'}
                          </TableCell>
                        </TableRow>
                        {isOpen ? (
                          <TableRow>
                            <TableCell colSpan={7} className='pt-0 pb-3'>
                              <div className='ws-inline-detail-box flex flex-wrap items-center justify-between gap-3 text-xs'>
                                <span className='ws-mono break-all'>
                                  {p.path ?? (zh ? '系统受限进程（普通权限无法打开句柄）' : 'Protected process (restricted under ordinary privileges)')}
                                </span>
                                <span className='ws-mono text-[11px] text-muted-foreground'>
                                  PPID {p.parentPid} · {zh ? '专用' : 'Private'}: {formatBytes(p.privateBytes)} · {zh ? '累计读/写' : 'Total R/W'}: {formatBytes(p.readBytes)} / {formatBytes(p.writeBytes)} · {p.access}
                                </span>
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
