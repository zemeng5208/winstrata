import { useState } from 'react'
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
import { copyFor } from './copy'
import { useHost } from './shell'
import type { PluginQueryResult } from './types'

type DiskVolume = {
  mount?: string
  total_bytes?: number
  free_bytes?: number
  fs?: string
}

export function DisksPage() {
  const session = useHost().plugins.find((item) => item.id === 'strata.disk')?.pid ?? 'idle'
  return <DisksPanel key={session} />
}

function DisksPanel() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const plugin = state.plugins.find((item) => item.id === 'strata.disk')
  const [result, setResult] = useState<PluginQueryResult | null>(null)
  const [notice, setNotice] = useState<string | null>(null)

  async function query(capability: 'disk.observe' | 'disk.smart' | 'disk.io' | 'disk.budget') {
    const res = await postCommand<PluginQueryResult>({
      command: 'disk-query',
      capability,
      payload: '{}',
    })
    setNotice(res.error)
    setResult(res.data)
  }

  const running =
    plugin?.enabled === true && plugin.phase === 'running'
  const volumes = Array.isArray(result?.volumes) ? (result.volumes as DiskVolume[]) : []
  const volumeChartData = volumes.flatMap(({ total_bytes, free_bytes, mount }) => {
    if (typeof total_bytes !== 'number' || typeof free_bytes !== 'number' ||
        total_bytes <= 0 || free_bytes < 0 || free_bytes > total_bytes) return []
    return [{
      name: mount ?? '-',
      usedGiB: Number(((total_bytes - free_bytes) / 1073741824).toFixed(2)),
      freeGiB: Number((free_bytes / 1073741824).toFixed(2)),
    }]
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

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>StrataDisk</CardTitle>
          <CardDescription>{copy.selectedRootLabel}: {state.selectedRoot ?? copy.storageIdle}</CardDescription>
        </CardHeader>
        <CardContent className='flex flex-col gap-4'>
          <div className='flex flex-wrap gap-2'>
            <Button type='button' size='sm' disabled={!running} onClick={() => void query('disk.observe')}>
              {copy.disksObserve}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running} onClick={() => void query('disk.smart')}>
              {copy.disksSmart}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running} onClick={() => void query('disk.io')}>
              {copy.disksIo}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running} onClick={() => void query('disk.budget')}>
              {copy.disksBudget}
            </Button>
          </div>
          {notice ? <p className='text-sm text-destructive'>{notice}</p> : null}

          {typeof result?.volumes === 'number' && typeof result.vol_free === 'number' ? (
            <p className='text-sm'>{copy.volumeCount} {result.volumes} · {copy.freeSpace} {formatBytes(result.vol_free)}</p>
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
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{copy.volumeMount}</TableHead>
                    <TableHead>{copy.volumeFs}</TableHead>
                    <TableHead>{copy.freeSpace}</TableHead>
                    <TableHead>{copy.totalSpace}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {volumes.map((vol, i) => (
                    <TableRow key={vol.mount ?? i}>
                      <TableCell className='ws-mono text-xs'>{vol.mount ?? '-'}</TableCell>
                      <TableCell className='ws-mono text-xs'>{vol.fs ?? '-'}</TableCell>
                      <TableCell className='ws-mono text-xs'>{formatBytes(vol.free_bytes)}</TableCell>
                      <TableCell className='ws-mono text-xs'>{formatBytes(vol.total_bytes)}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
          ) : null}

          {result ? <pre className='ws-pre ws-mono'>{JSON.stringify(result, null, 2)}</pre> : null}
        </CardContent>
      </Card>
    </section>
  )
}
