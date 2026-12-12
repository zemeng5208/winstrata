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
import { postCommand } from './api'
import { copyFor } from './copy'
import { useHost } from './shell'
import type { PluginQueryResult } from './types'

export function NetworkPage() {
  const session = useHost().plugins.find((item) => item.id === 'strata.net')?.pid ?? 'idle'
  return <NetworkPanel key={session} />
}

function NetworkPanel() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const plugin = state.plugins.find((item) => item.id === 'strata.net')
  const [result, setResult] = useState<PluginQueryResult | null>(null)
  const [notice, setNotice] = useState<string | null>(null)

  async function query(capability: 'net.observe' | 'net.topology' | 'net.policy' | 'net.discover') {
    const res = await postCommand<PluginQueryResult>({
      command: 'net-query',
      capability,
      payload: '{}',
    })
    setNotice(res.error)
    setResult(res.data)
  }

  const running =
    plugin?.enabled === true && plugin.phase === 'running'
  const fields = result
    ? Object.entries(result).filter(([, value]) => typeof value !== 'object')
    : []

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.networkTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.networkBody}</p>
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Badge variant={running ? 'default' : 'secondary'}>
          {plugin?.phase ?? 'stopped'}
        </Badge>
        <Badge variant='outline'>{plugin?.availability ?? 'not_observed'}</Badge>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.networkIdleHint}</AlertDescription>
        </Alert>
      )}

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>StrataNet</CardTitle>
          <CardDescription>{copy.activityScopeTitle}: {state.onboarding.scope.interfaces.join(', ') || copy.none}</CardDescription>
        </CardHeader>
        <CardContent className='flex flex-col gap-4'>
          <div className='flex flex-wrap gap-2'>
            <Button type='button' size='sm' disabled={!running} onClick={() => void query('net.observe')}>
              {copy.networkObserve}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running} onClick={() => void query('net.topology')}>
              {copy.networkTopology}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running} onClick={() => void query('net.policy')}>
              {copy.networkPolicy}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running} onClick={() => void query('net.discover')}>
              {copy.networkDiscover}
            </Button>
          </div>
          {notice ? <p className='text-sm text-destructive'>{notice}</p> : null}
          {fields.length > 0 ? (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{copy.telemetryKey}</TableHead>
                  <TableHead>{copy.telemetryValue}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {fields.map(([key, value]) => (
                  <TableRow key={key}>
                    <TableCell className='ws-mono text-xs'>{key}</TableCell>
                    <TableCell className='ws-mono text-xs'>{JSON.stringify(value)}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          ) : null}
          {result ? <pre className='ws-pre ws-mono'>{JSON.stringify(result, null, 2)}</pre> : null}
        </CardContent>
      </Card>
    </section>
  )
}
