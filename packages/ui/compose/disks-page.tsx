import { Fragment, useState } from 'react'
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
import { formatBytes } from './api'
import { copyFor, resolveLanguage } from './copy'
import { useHost } from './shell'
import { usePluginQuery } from './telemetry-page'

type DiskVolume = {
  mount?: string
  total_bytes?: number
  free_bytes?: number
  fs?: string
  label?: string
  media?: string
}

const observe = { command: 'disk-query', capability: 'disk.observe' }

export function DisksPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const { plugin, result, notice, failed, running, busy, query } = usePluginQuery('strata.disk', observe)
  const [expandedMount, setExpandedMount] = useState<string | null>(null)
  const volumes = Array.isArray(result?.volumes) ? (result.volumes as DiskVolume[]) : []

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
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.disksTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.disksBody}</p>
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Badge variant={running ? 'default' : 'secondary'}>
          {plugin?.phase ?? 'stopped'}
        </Badge>
        <Badge variant='outline'>{plugin?.availability ?? 'not_observed'}</Badge>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.disksIdleHint}</AlertDescription>
        </Alert>
      )}

      {/* Animated Volume Cards + Live D1 I/O Pulse Hero */}
      <div className='grid grid-cols-1 gap-3 md:grid-cols-3'>
        {volumes.slice(0, 2).map((vol, idx) => {
          const total = vol.total_bytes ?? 0
          const free = vol.free_bytes ?? 0
          const used = Math.max(0, total - free)
          const pct = total > 0 ? Math.round((used / total) * 100) : 0
          return (
            <Card key={vol.mount ?? idx} className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
              <CardHeader className='pb-1'>
                <div className='flex items-center justify-between gap-2'>
                  <CardTitle className='text-base'>{vol.mount ?? '-'}</CardTitle>
                  <Badge variant='outline'>{pct}%</Badge>
                </div>
                <CardDescription>
                  {formatBytes(used)} / {formatBytes(total)} · {vol.fs ?? '-'}
                </CardDescription>
              </CardHeader>
              <CardContent>
                <div className='ws-anim-bar'>
                  <div
                    className='ws-anim-bar-fill'
                    style={{
                      width: `${pct}%`,
                      background: idx === 0 ? 'linear-gradient(90deg,#2563eb,#60a5fa)' : 'linear-gradient(90deg,#059669,#34d399)',
                    }}
                  />
                </div>
              </CardContent>
            </Card>
          )
        })}

        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader className='pb-1'>
            <CardTitle className='text-base'>{zh ? '实时 I/O 脉冲 (D1)' : 'Live I/O Pulse (D1)'}</CardTitle>
            <CardDescription>
              {running ? (zh ? '实时卷监测活跃 · 点击下方行展开详情' : 'Active · Click any row to expand details') : copy.unobserved}
            </CardDescription>
          </CardHeader>
          <CardContent>
            <div className='ws-io-pulse' aria-hidden='true'>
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

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>StrataDisk</CardTitle>
          <CardDescription>{copy.selectedRootLabel}: {state.selectedRoot ?? copy.storageIdle}</CardDescription>
        </CardHeader>
        <CardContent className='flex flex-col gap-4'>
          <div className='flex flex-wrap gap-2'>
            <Button type='button' size='sm' disabled={!running || busy} onClick={() => query(observe)}>
              {copy.disksObserve}
            </Button>
            <Button
              type='button'
              size='sm'
              variant='outline'
              disabled={!running || busy}
              onClick={() => query({ command: 'disk-query', capability: 'disk.smart' })}
            >
              {copy.disksSmart}
            </Button>
            <Button
              type='button'
              size='sm'
              variant='outline'
              disabled={!running || busy}
              onClick={() => query({ command: 'disk-query', capability: 'disk.io' })}
            >
              {copy.disksIo}
            </Button>
            <Button
              type='button'
              size='sm'
              variant='outline'
              disabled={!running || busy}
              onClick={() => query({ command: 'disk-query', capability: 'disk.budget' })}
            >
              {copy.disksBudget}
            </Button>
          </div>
          {notice ? (
            <p role={failed ? 'alert' : 'status'} className={failed ? 'text-sm text-destructive' : 'text-sm'}>
              {notice}
            </p>
          ) : null}

          {typeof result?.volumes === 'number' && typeof result.vol_free === 'number' ? (
            <p className='text-sm'>{copy.volumeCount} {result.volumes} · {copy.freeSpace} {formatBytes(result.vol_free)}</p>
          ) : typeof result?.volume_count === 'number' ? (
            <p className='text-sm'>{copy.volumeCount} {volumes.length} / {result.volume_count}</p>
          ) : null}

          {volumeChartData.length > 0 ? (
            <div className='flex flex-col gap-2'>
              <div className='text-sm font-medium'>{copy.disksChartTitle}</div>
              <div className='h-48 w-full'>
                <ResponsiveContainer width='100%' height='100%'>
                  <BarChart data={volumeChartData} margin={{ top: 8, right: 8, left: -12, bottom: 0 }}>
                    <CartesianGrid strokeDasharray='3 3' opacity={0.25} />
                    <XAxis dataKey='name' tick={{ fontSize: 11 }} />
                    <YAxis tick={{ fontSize: 11 }} />
                    <ChartTooltip />
                    <Bar dataKey='usedGiB' fill='var(--chart-1)' radius={[4, 4, 0, 0]} />
                    <Bar dataKey='freeGiB' fill='var(--chart-2)' radius={[4, 4, 0, 0]} />
                  </BarChart>
                </ResponsiveContainer>
              </div>
            </div>
          ) : null}

          {volumes.length ? (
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
                              <div>
                                <strong>{vol.mount ?? '-'}</strong> · {zh ? '文件系统' : 'FS'}: <span className='ws-mono'>{vol.fs ?? '-'}</span>
                              </div>
                              <div>
                                {zh ? '已用空间' : 'Used'}: <strong className='ws-mono'>{formatBytes(used)}</strong> · {zh ? '剩余空间' : 'Free'}: <strong className='ws-mono'>{formatBytes(free)}</strong>
                              </div>
                              <div className='text-muted-foreground'>
                                {zh ? '提示：点击上方 SMART 或 进程 I/O 获取物理健康与逐进程读写归因。' : 'Use SMART or Process I/O above for drive health and attribution.'}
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
          ) : Array.isArray(result?.volumes) ? (
            <p role='status'>{copy.unobserved}</p>
          ) : null}

          {result && !Array.isArray(result.volumes) ? (
            <pre className='ws-pre ws-mono'>{JSON.stringify(result, null, 2)}</pre>
          ) : null}
        </CardContent>
      </Card>
    </section>
  )
}
