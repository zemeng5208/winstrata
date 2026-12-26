import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { Alert, AlertDescription } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { runningPhase } from './api'
import { copyFor, resolveLanguage } from './copy'
import { StructuredDataView } from './data-viz'
import { useHost } from './shell'
import type { FilterResult } from './types'

const fields = ['path', 'event', 'process', 'app', 'protocol', 'ip', 'port', 'iface'] as const

async function applyFilter(payload: string): Promise<FilterResult> {
  const response = await fetch('/command', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ command: 'filter-apply', payload }),
  })
  return response.json().catch(() => ({}))
}

export function FilterPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const plugin = state.plugins.find((item) => item.id === 'strata.filter')
  const [field, setField] = useState<(typeof fields)[number]>('path')
  const [mode, setMode] = useState<'include' | 'exclude'>('exclude')
  const [value, setValue] = useState('')
  const [result, setResult] = useState<FilterResult | null>(null)

  async function save() {
    setResult(await applyFilter(JSON.stringify({ op: 'rule', field, mode, value })))
  }

  async function show() {
    setResult(await applyFilter(JSON.stringify({ op: 'show' })))
  }

  const running = runningPhase(plugin)
  return (
    <section className='flex flex-col gap-3'>
      <div className='ws-page-head glass ws-card-glass' data-kind={cardKind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>{copy.filtersTitle}</h1>
            <Badge variant={running ? 'default' : 'secondary'}>{running ?? copy.filtersIdle}</Badge>
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>{running ? copy.filtersBody + ' ' + copy.pluginSession : copy.pluginInstructions}</p>
        </div>
        <div className='flex flex-wrap items-center gap-1.5 shrink-0'>
          <Button type='button' size='sm' disabled={!running || !value.trim()} onClick={() => void save()}>{copy.filtersSave}</Button>
          <Button type='button' size='sm' variant='outline' onClick={() => void show()}>{copy.filtersShow}</Button>
          <Button size='sm' variant='outline' asChild>
            <Link to='/settings/capture-policy'>{copy.capturePolicyOpen}</Link>
          </Button>
        </div>
      </div>

      <div className='grid grid-cols-1 gap-3 sm:grid-cols-4'>
        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader>
            <CardDescription>{copy.filtersKept}</CardDescription>
            <CardTitle className='ws-num text-xl'>{running && result?.enabled ? result.kept ?? '—' : '—'}</CardTitle>
          </CardHeader>
        </Card>
        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader>
            <CardDescription>{copy.filtersAvoided}</CardDescription>
            <CardTitle className='ws-num text-xl'>{running && result?.enabled ? result.avoided ?? '—' : '—'}</CardTitle>
          </CardHeader>
        </Card>
        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader>
            <CardDescription>{copy.filtersOverhead}</CardDescription>
            <CardTitle className='ws-num text-xl'>{running && result?.enabled ? result.overhead ?? '—' : '—'}</CardTitle>
          </CardHeader>
        </Card>
        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader>
            <CardDescription>{copy.pluginsColState}</CardDescription>
            <CardContent className='px-0 pt-1'>
              <Badge variant={running ? 'default' : 'secondary'}>
                {running ?? copy.filtersIdle}
              </Badge>
            </CardContent>
          </CardHeader>
        </Card>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.filtersBody}</AlertDescription>
        </Alert>
      )}

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle className='text-sm'>{copy.capturePolicyTitle}</CardTitle>
          <CardDescription>{copy.capturePolicyFilterHint}</CardDescription>
          <CardAction>
            <Button size='sm' variant='outline' asChild>
              <Link to='/settings/capture-policy'>{copy.capturePolicyOpen}</Link>
            </Button>
          </CardAction>
        </CardHeader>
      </Card>

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>{copy.filtersTitle}</CardTitle>
        </CardHeader>
        <CardContent className='flex flex-col gap-4'>
          <div className='flex flex-col gap-2'>
            <span className='text-sm font-medium'>{copy.filtersField}</span>
            <div className='flex flex-wrap gap-2'>
              {fields.map((item) => (
                <Button
                  key={item}
                  type='button'
                  size='sm'
                  variant={field === item ? 'default' : 'outline'}
                  onClick={() => setField(item)}
                >
                  {item}
                </Button>
              ))}
            </div>
          </div>

          <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
            <div
              className={`rounded-xl border p-3 flex flex-col gap-2 cursor-pointer transition ${
                mode === 'include' ? 'border-emerald-500 bg-emerald-500/10' : 'border-border/60'
              }`}
              onClick={() => setMode('include')}
            >
              <div className='flex items-center justify-between'>
                <span className='text-sm font-semibold'>{copy.filtersInclude}</span>
                <Badge variant={mode === 'include' ? 'default' : 'outline'}>Whitelist</Badge>
              </div>
              <Button
                type='button'
                size='sm'
                variant={mode === 'include' ? 'default' : 'outline'}
                onClick={() => setMode('include')}
              >
                {copy.filtersInclude}
              </Button>
            </div>
            <div
              className={`rounded-xl border p-3 flex flex-col gap-2 cursor-pointer transition ${
                mode === 'exclude' ? 'border-rose-500 bg-rose-500/10' : 'border-border/60'
              }`}
              onClick={() => setMode('exclude')}
            >
              <div className='flex items-center justify-between'>
                <span className='text-sm font-semibold'>{copy.filtersExclude}</span>
                <Badge variant={mode === 'exclude' ? 'destructive' : 'outline'}>Blacklist</Badge>
              </div>
              <Button
                type='button'
                size='sm'
                variant={mode === 'exclude' ? 'default' : 'outline'}
                onClick={() => setMode('exclude')}
              >
                {copy.filtersExclude}
              </Button>
            </div>
          </div>

          <div className='grid grid-cols-1 gap-3 md:grid-cols-2 items-end'>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>
                {copy.filtersField}: <span className='ws-mono'>{field}</span> — {copy.filtersValue}
              </span>
              <Input value={value} onChange={(event) => setValue(event.target.value)} />
            </label>
            <div className='ws-sub-pill p-2.5 text-xs text-muted-foreground'>
              <div><strong className='text-foreground'>{zh ? '当前生效监控目录' : 'Scoped Roots'}:</strong> <span className='ws-mono'>{state.onboarding.scope.roots.join(', ') || '—'}</span></div>
              <div><strong className='text-foreground'>{zh ? '监控接口' : 'Scoped NICs'}:</strong> <span className='ws-mono'>{state.onboarding.scope.interfaces.join(', ') || '—'}</span></div>
            </div>
          </div>
          {result ? <StructuredDataView data={result} zh={zh} /> : null}
        </CardContent>
      </Card>
    </section>
  )
}
