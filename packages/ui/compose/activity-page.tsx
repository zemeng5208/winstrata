import { Download } from 'lucide-react'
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
import { downloadExport, toCsv } from './api'
import { copyFor } from './copy'
import { useHost } from './shell'

const systemPluginIds = [
  'strata.process',
  'strata.services',
  'strata.startup',
  'strata.trace',
  'strata.registry',
  'strata.env',
] as const

export function ActivityPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'

  const systemPlugins = systemPluginIds.map((id) => {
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
  })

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
    <section className='flex flex-col gap-4'>
      <div className='flex flex-wrap items-start justify-between gap-3'>
        <div>
          <h1 className='text-2xl font-semibold'>{copy.activityTitle}</h1>
          <p className='text-sm text-muted-foreground'>{copy.activityBody}</p>
        </div>
        <div className='flex flex-wrap gap-2'>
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

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>{copy.activityCollectorsTitle}</CardTitle>
          <CardDescription>
            {copy.collectors}: {state.collectors || copy.none} · {copy.run}: {state.run || copy.stopped}
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>{copy.pluginsColName}</TableHead>
                <TableHead>{copy.pluginsColId}</TableHead>
                <TableHead>{copy.pluginsColPlan}</TableHead>
                <TableHead>{copy.pluginsColState}</TableHead>
                <TableHead>{copy.pluginsColPhase}</TableHead>
                <TableHead>{copy.pluginsColGrants}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {systemPlugins.map((plugin) => (
                <TableRow key={plugin.id}>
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
                  <TableCell className='ws-mono text-xs'>{plugin.grants.join(', ') || copy.none}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>{copy.activityScopeTitle}</CardTitle>
          <CardDescription>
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
                    <Badge key={item} variant='outline' className='ws-mono text-xs'>
                      {item}
                    </Badge>
                  ))}
                </div>
              )}
            </div>
          ))}
        </CardContent>
      </Card>
    </section>
  )
}
