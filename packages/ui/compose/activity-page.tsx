import { useMemo, useState } from 'react'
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
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { downloadExport, toCsv } from './api'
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

export function ActivityPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'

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

      {/* Left Source List + Right Master-Detail with Sort & Search Rules */}
      <div className='grid grid-cols-1 gap-4 lg:grid-cols-[180px_minmax(0,1fr)] items-start'>
        <Card className='glass ws-card-glass py-3 gap-2' data-kind={cardKind}>
          <CardHeader className='px-3 pb-1'>
            <CardTitle className='text-xs uppercase tracking-wide text-muted-foreground'>
              {zh ? '6 合 1 采集源' : '6-in-1 Sources'}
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

        <div className='flex flex-col gap-4 min-w-0'>
          <Card className='glass ws-card-glass' data-kind={cardKind}>
            <CardHeader>
              <CardTitle>{copy.activityCollectorsTitle}</CardTitle>
              <CardDescription>
                {copy.collectors}: {state.collectors || copy.none} · {copy.run}: {state.run || copy.stopped}
              </CardDescription>
            </CardHeader>
            <CardContent className='flex flex-col gap-3'>
              {/* Sort Rules & Search Rules Toolbar */}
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

              <div className='grid grid-cols-1 gap-3 xl:grid-cols-[minmax(0,1.4fr)_minmax(240px,0.85fr)] items-start'>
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
        </div>
      </div>
    </section>
  )
}
