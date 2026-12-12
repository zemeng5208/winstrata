import { useState } from 'react'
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

export function TelemetryPage() {
  const session = useHost().plugins.filter((item) => ['strata.health', 'strata.budget'].includes(item.id)).map((item) => item.pid).join('-')
  return <TelemetryPanel key={session} />
}

function TelemetryPanel() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const [health, setHealth] = useState<PluginQueryResult | null>(null)
  const [budget, setBudget] = useState<PluginQueryResult | null>(null)

  const startup = state.startup
  const duration = (us: number | null) => us == null ? '—' : (us / 1000).toFixed(2) + ' ms'
  const memory = (kib: number | null) => kib == null ? '—' : formatBytes(kib * 1024)

  const pulsePlugin = state.plugins.find((item) => item.id === 'strata.pulse')
  const healthPlugin = state.plugins.find((item) => item.id === 'strata.health')
  const budgetPlugin = state.plugins.find((item) => item.id === 'strata.budget')

  async function queryHealth() {
    const res = await postCommand<PluginQueryResult>({ command: 'health-query' })
    setHealth(res.data)
  }

  async function queryBudget() {
    const res = await postCommand<PluginQueryResult>({ command: 'budget-query', payload: '' })
    setBudget(res.data)
  }

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.telemetryTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.telemetryBody}</p>
      </div>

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

      <Alert>
        <AlertDescription>{copy.telemetryIdleHint}</AlertDescription>
      </Alert>

      <div className='grid grid-cols-1 gap-4 md:grid-cols-3'>
        {[pulsePlugin, healthPlugin, budgetPlugin].map((plugin, index) => (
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
            <CardDescription>{health?.enabled ? copy.yes : copy.telemetryIdleHint}</CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div>
              <Button type='button' size='sm' disabled={healthPlugin?.phase !== 'running'} onClick={() => void queryHealth()}>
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
            <CardDescription>{budget?.enabled ? copy.yes : copy.telemetryIdleHint}</CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div>
              <Button type='button' size='sm' disabled={budgetPlugin?.phase !== 'running'} onClick={() => void queryBudget()}>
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
