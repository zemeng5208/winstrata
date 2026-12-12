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
import { copyFor, resolveLanguage } from './copy'
import { useHost } from './shell'
import { usePluginQuery } from './telemetry-page'

const observe = { command: 'net-query', capability: 'net.observe' }

export function NetworkPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const { plugin, result, notice, failed, running, busy, query } = usePluginQuery('strata.net', observe)
  const fields = result
    ? Object.entries(result).filter(([key, value]) => key !== 'enabled' && key !== 'ok' && typeof value !== 'object')
    : []

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.networkTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.networkBody}</p>
        {running ? <p className='text-sm text-muted-foreground'>
          {zh ? '进入此页时读取一次网络快照并更新本地汇总统计。需要最新数据时请手动刷新。'
            : 'Opening this page reads one network snapshot and updates local aggregate statistics. Refresh for the latest data.'}
        </p> : null}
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
            <Button type='button' size='sm' disabled={!running || busy}
              onClick={() => query(observe)}>
              {copy.networkObserve}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running || busy}
              onClick={() => query({ command: 'net-query', capability: 'net.topology' })}>
              {copy.networkTopology}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running || busy}
              onClick={() => query({ command: 'net-query', capability: 'net.policy' })}>
              {copy.networkPolicy}
            </Button>
            <Button type='button' size='sm' variant='outline' disabled={!running || busy}
              onClick={() => query({ command: 'net-query', capability: 'net.discover' })}>
              {copy.networkDiscover}
            </Button>
          </div>
          {notice ? <p role={failed ? 'alert' : 'status'} className={failed ? 'text-sm text-destructive' : 'text-sm'}>{notice}</p> : null}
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
                    <TableCell className='ws-mono text-xs'>{String(value)}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          ) : null}
          {result && (!fields.length || Object.values(result).some((value) => value && typeof value === 'object'))
            ? <pre className='ws-pre ws-mono'>{JSON.stringify(result, null, 2)}</pre> : null}
        </CardContent>
      </Card>
    </section>
  )
}
