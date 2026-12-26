import { Fragment, useCallback, useEffect, useState } from 'react'
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip as ChartTooltip, XAxis, YAxis } from 'recharts'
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
import { formatBytes, postCommand } from './api'
import { copyFor, resolveLanguage } from './copy'
import { StructuredDataView } from './data-viz'
import { DiskReading } from './disk-reading'
import { useHost } from './shell'

type DiskVolume = {
  mount?: string
  total_bytes?: number
  free_bytes?: number
  fs?: string
  label?: string
  media?: string
}

type DiskSections = {
  observe?: Record<string, unknown>
  smart?: Record<string, unknown>
  io?: Record<string, unknown>
  budget?: Record<string, unknown>
}

export function DisksPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const plugin = state.plugins.find((entry) => entry.id === 'strata.disk')
  const running = plugin?.phase === 'running'
  const [sections, setSections] = useState<DiskSections>({})
  const [busy, setBusy] = useState(false)
  const [notice, setNotice] = useState<string | null>(null)
  const [failed, setFailed] = useState(false)
  const [expandedMount, setExpandedMount] = useState<string | null>(null)

  const loadAll = useCallback(async (signal?: AbortSignal) => {
    if (!running || signal?.aborted) return
    setBusy(true)
    setNotice(null)
    setFailed(false)
    const next: DiskSections = {}
    let firstError: string | null = null
    for (const [key, cap] of [
      ['observe', 'disk.observe'],
      ['smart', 'disk.smart'],
      ['io', 'disk.io'],
      ['budget', 'disk.budget'],
    ] as const) {
      if (signal?.aborted) return
      try {
        const res = await postCommand({ command: 'disk-query', capability: cap }, signal)
        if (signal?.aborted) return
        if (res.ok && res.data && typeof res.data === 'object') {
          next[key] = res.data as Record<string, unknown>
        } else if (!firstError && res.error) {
          firstError = res.error
        }
      } catch (err) {
        if (signal?.aborted) return
        if (!firstError) firstError = String(err)
      }
    }
    if (signal?.aborted) return
    setSections((prev) => ({ ...prev, ...next }))
    if (firstError) {
      setFailed(true)
      setNotice(firstError)
    }
    setBusy(false)
  }, [running])

  useEffect(() => {
    if (!running) {
      setSections({})
      return
    }
    const controller = new AbortController()
    void loadAll(controller.signal)
    return () => controller.abort()
  }, [running, loadAll])

  const volumes = Array.isArray(sections.observe?.volumes)
    ? (sections.observe?.volumes as DiskVolume[])
    : []

  const volumeChartData = volumes.flatMap(({ total_bytes, free_bytes, mount }) => {
    if (
      typeof total_bytes !== 'number' ||
      typeof free_bytes !== 'number' ||
      total_bytes <= 0 ||
      free_bytes < 0 ||
      free_bytes > total_bytes
    ) {
      return []
    }
    return [
      {
        name: mount ?? '-',
        usedGiB: Number(((total_bytes - free_bytes) / 1073741824).toFixed(2)),
        freeGiB: Number((free_bytes / 1073741824).toFixed(2)),
      },
    ]
  })

  return (
    <section className='flex flex-col gap-3'>
      {/* Unified Single-Page Header (Zero Redundant Sub-Tabs) */}
      <div className='ws-page-head glass ws-card-glass' data-kind={cardKind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>{copy.disksTitle}</h1>
            <Badge variant={running ? 'default' : 'secondary'}>{plugin?.phase ?? 'stopped'}</Badge>
            <Badge variant='outline'>{plugin?.availability ?? 'not_observed'}</Badge>
            {volumes.length > 0 ? (
              <span className='ws-badge-blue'>{volumes.length} {zh ? '个逻辑卷' : 'volumes'}</span>
            ) : null}
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>
            {copy.selectedRootLabel}: {state.selectedRoot ?? copy.storageIdle} · {zh ? '全量同页展示逻辑卷容量、物理盘 SMART 健康、进程 I/O 归因与采集预算' : 'All-in-one view: logical volumes, SMART health, process I/O attribution & disk budget'}
          </p>
        </div>
        <div className='flex flex-wrap items-center gap-1.5 shrink-0'>
          <Button type='button' size='sm' disabled={!running || busy} onClick={() => void loadAll()}>
            {busy ? (zh ? '刷新中…' : 'Refreshing…') : (zh ? '刷新全部磁盘数据' : 'Refresh All Disk Data')}
          </Button>
        </div>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.disksIdleHint}</AlertDescription>
        </Alert>
      )}
      {notice ? (
        <Alert variant={failed ? 'destructive' : 'default'}>
          <AlertDescription>{notice}</AlertDescription>
        </Alert>
      ) : null}

      <DiskReading zh={zh} />

      {/* Section 1: Animated Volume Hero Cards + Live D1 I/O Pulse */}
      {volumes.length > 0 ? (
        <div className='grid grid-cols-1 gap-3 md:grid-cols-3'>
          {volumes.map((vol, idx) => {
            const total = vol.total_bytes ?? 0
            const free = vol.free_bytes ?? 0
            const used = Math.max(0, total - free)
            const pct = total > 0 ? Math.round((used / total) * 100) : 0
            return (
              <Card key={vol.mount ?? idx} className='glass ws-card-glass min-w-0 py-3.5 gap-2' data-kind={cardKind}>
                <CardHeader className='pb-0'>
                  <div className='flex items-center justify-between gap-2 min-w-0'>
                    <CardTitle className='text-base min-w-0 break-all'>{vol.mount ?? '-'}</CardTitle>
                    <span className={`${pct > 85 ? 'ws-badge-red' : 'ws-badge-blue'} shrink-0`}>{pct}%</span>
                  </div>
                  <CardDescription className='text-xs wrap-anywhere'>
                    {formatBytes(used)} / {formatBytes(total)} · {vol.fs ?? '-'} · {zh ? '可用' : 'Free'} {formatBytes(free)}
                  </CardDescription>
                </CardHeader>
                <CardContent>
                  <div className='ws-anim-bar'>
                    <div
                      className='ws-anim-bar-fill'
                      style={{
                        width: `${pct}%`,
                        background:
                          pct > 85
                            ? 'linear-gradient(90deg,#f59e0b,#ef4444)'
                            : idx % 2 === 0
                              ? 'linear-gradient(90deg,#2563eb,#60a5fa)'
                              : 'linear-gradient(90deg,#059669,#34d399)',
                      }}
                    />
                  </div>
                </CardContent>
              </Card>
            )
          })}

          <Card className='glass ws-card-glass py-3.5 gap-2' data-kind={cardKind}>
            <CardHeader className='pb-0'>
              <CardTitle className='text-base'>{zh ? '实时 I/O 脉冲 (D1)' : 'Live I/O Pulse (D1)'}</CardTitle>
              <CardDescription className='text-xs'>
                {running ? (zh ? '点击下方任意卷行展开附着详情' : 'Click any volume row below for details') : copy.unobserved}
              </CardDescription>
            </CardHeader>
            <CardContent>
              <div className='ws-io-pulse' aria-hidden='true' style={{ height: 34 }}>
                {[42, 74, 90, 58, 48, 76, 62, 84].map((h, i) => (
                  <i
                    key={i}
                    style={{
                      height: `${running ? h : 25}%`,
                      background: i < 4 ? 'linear-gradient(180deg,#3b82f6,#60a5fa)' : 'linear-gradient(180deg,#10b981,#34d399)',
                      opacity: running ? 1 : 0.35,
                    }}
                  />
                ))}
              </div>
            </CardContent>
          </Card>
        </div>
      ) : null}

      {/* Section 2: Logical Volumes Table (inline expandable details) + Capacity Bar Chart */}
      {volumes.length > 0 ? (
        <div className='ws-grid-disks'>
          <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
            <CardHeader className='pb-0'>
              <div className='flex items-center justify-between gap-2'>
                <CardTitle className='text-base'>{zh ? '逻辑卷与容量分析表' : 'Logical Volumes & Capacity'}</CardTitle>
                <span className='ws-badge-blue'>
                  {volumes.length}{typeof sections.observe?.volume_count === 'number' ? ` / ${sections.observe.volume_count}` : ''} {zh ? '卷' : 'vol(s)'}
                </span>
              </div>
            </CardHeader>
            <CardContent>
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{copy.volumeMount}</TableHead>
                    <TableHead>{copy.volumeFs}</TableHead>
                    <TableHead>{copy.freeSpace}</TableHead>
                    <TableHead>{copy.totalSpace}</TableHead>
                    <TableHead>{zh ? '已用占比' : 'Usage'}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {volumes.map((vol, i) => {
                    const key = vol.mount ?? String(i)
                    const total = vol.total_bytes ?? 0
                    const free = vol.free_bytes ?? 0
                    const used = Math.max(0, total - free)
                    const pct = total > 0 ? Math.round((used / total) * 100) : 0
                    const isOpen = expandedMount === key
                    return (
                      <Fragment key={key}>
                        <TableRow
                          className='cursor-pointer'
                          onClick={() => setExpandedMount((prev) => (prev === key ? null : key))}
                        >
                          <TableCell className='ws-mono text-xs font-semibold'>
                            {isOpen ? '▾ ' : '▸ '}
                            {vol.mount ?? '-'}
                          </TableCell>
                          <TableCell className='ws-mono text-xs'>{vol.fs ?? '-'}</TableCell>
                          <TableCell className='ws-mono text-xs'>{formatBytes(vol.free_bytes)}</TableCell>
                          <TableCell className='ws-mono text-xs'>{formatBytes(vol.total_bytes)}</TableCell>
                          <TableCell className='w-36'>
                            <div className='flex items-center gap-2'>
                              <div className='ws-anim-bar flex-1' style={{ height: 6 }}>
                                <div
                                  className='ws-anim-bar-fill'
                                  style={{
                                    width: `${pct}%`,
                                    background: pct > 85 ? '#ef4444' : 'linear-gradient(90deg,#2563eb,#10b981)',
                                  }}
                                />
                              </div>
                              <span className='ws-num text-xs'>{pct}%</span>
                            </div>
                          </TableCell>
                        </TableRow>
                        {isOpen ? (
                          <TableRow>
                            <TableCell colSpan={5} className='pt-0 pb-3'>
                              <div className='ws-inline-detail-box flex flex-wrap items-center justify-between gap-3 text-xs'>
                                <div className='flex flex-wrap gap-3'>
                                  <span>{zh ? '挂载点' : 'Mount'}: <strong className='ws-mono'>{vol.mount ?? '-'}</strong></span>
                                  <span>{zh ? '文件系统' : 'FS'}: <strong className='ws-mono'>{vol.fs ?? '-'}</strong></span>
                                  <span>{zh ? '已用空间' : 'Used'}: <strong>{formatBytes(used)}</strong></span>
                                  <span>{zh ? '剩余空间' : 'Free'}: <strong>{formatBytes(free)}</strong></span>
                                  <span>{zh ? '总容量' : 'Total'}: <strong>{formatBytes(total)}</strong></span>
                                </div>
                              </div>
                            </TableCell>
                          </TableRow>
                        ) : null}
                      </Fragment>
                    )
                  })}
                </TableBody>
              </Table>
            </CardContent>
          </Card>

          {volumeChartData.length > 0 ? (
            <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
              <CardHeader className='pb-0'>
                <CardTitle className='text-base'>{copy.disksChartTitle}</CardTitle>
                <CardDescription className='text-xs'>{zh ? '已用 GiB (蓝) vs 可用 GiB (绿)' : 'Used GiB vs Free GiB'}</CardDescription>
              </CardHeader>
              <CardContent className='h-56 min-w-0'>
                <ResponsiveContainer width='100%' height={224} minWidth={1}>
                  <BarChart data={volumeChartData} margin={{ top: 8, right: 8, left: -12, bottom: 0 }}>
                    <CartesianGrid strokeDasharray='3 3' opacity={0.25} />
                    <XAxis dataKey='name' tick={{ fontSize: 11 }} />
                    <YAxis tick={{ fontSize: 11 }} />
                    <ChartTooltip />
                    <Bar dataKey='usedGiB' fill='#2563eb' radius={[5, 5, 0, 0]} />
                    <Bar dataKey='freeGiB' fill='#10b981' radius={[5, 5, 0, 0]} />
                  </BarChart>
                </ResponsiveContainer>
              </CardContent>
            </Card>
          ) : null}
        </div>
      ) : null}

      {/* Section 3: Physical Disk SMART Health & Remaining Life (Always visible on same page) */}
      {sections.smart ? (
        <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
          <CardHeader className='pb-0'>
            <div className='flex items-center justify-between gap-2'>
              <CardTitle className='text-base'>{zh ? '物理硬盘 SMART 健康与寿命可视化' : 'Physical Disk SMART Health Dashboard'}</CardTitle>
              <span className='ws-badge-green ws-mono'>disk.smart</span>
            </div>
            <CardDescription className='text-xs'>
              {zh ? '直接读取 NVMe / SATA 物理盘健康状态、剩余寿命与温度传感器，权限受限项诚实标明原因' : 'Reads NVMe/SATA health log, remaining life & temperature; restricted fields reported honestly'}
            </CardDescription>
          </CardHeader>
          <CardContent>
            <StructuredDataView data={sections.smart} zh={zh} />
          </CardContent>
        </Card>
      ) : null}

      {/* Section 4: Process Disk I/O Attribution + Disk Budget & Throttling Side-by-Side */}
      {sections.io || sections.budget ? (
        <div className='ws-grid-2col'>
          {sections.io ? (
            <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
              <CardHeader className='pb-0'>
                <div className='flex items-center justify-between gap-2'>
                  <CardTitle className='text-base'>{zh ? '进程磁盘 I/O 归因分析' : 'Process Disk I/O Attribution'}</CardTitle>
                  <span className='ws-badge-blue ws-mono'>disk.io</span>
                </div>
              </CardHeader>
              <CardContent>
                <StructuredDataView data={sections.io} zh={zh} />
              </CardContent>
            </Card>
          ) : null}

          {sections.budget ? (
            <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
              <CardHeader className='pb-0'>
                <div className='flex items-center justify-between gap-2'>
                  <CardTitle className='text-base'>{zh ? '磁盘采集预算与限流状态' : 'Disk Budget & Throttling Status'}</CardTitle>
                  <span className='ws-badge-blue ws-mono'>disk.budget</span>
                </div>
              </CardHeader>
              <CardContent>
                <StructuredDataView data={sections.budget} zh={zh} />
              </CardContent>
            </Card>
          ) : null}
        </div>
      ) : null}
    </section>
  )
}
