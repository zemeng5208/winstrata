import { useState } from 'react'
import { Alert, AlertDescription } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { Textarea } from '../vendor/shadcn-admin/src/components/ui/textarea'
import { runningPhase } from './api'
import { copyFor } from './copy'
import { useHost } from './shell'
import type { ScriptResult } from './types'

const languages = ['python', 'javascript', 'typescript'] as const

function encode(text: string) {
  const bytes = new TextEncoder().encode(text)
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary)
}

async function workbench(payload: string): Promise<ScriptResult> {
  const response = await fetch('/command', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ command: 'script-workbench', payload }),
  })
  return response.json().catch(() => ({}))
}

async function sendSource(op: string, fields: Record<string, unknown>, source: string) {
  const data = encode(source)
  const size = 480
  if (data.length <= size) {
    return workbench(JSON.stringify({ op, ...fields, data }))
  }
  let part = 0
  let last: ScriptResult = {}
  for (let index = 0; index < data.length; index += size) {
    const end = index + size >= data.length
    last = await workbench(
      JSON.stringify({
        op,
        ...fields,
        part,
        end,
        data: data.slice(index, index + size),
      }),
    )
    if (last.enabled === false || (last.pending === false && last.ok === false)) return last
    part += 1
  }
  return last
}

export function ScriptPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const plugin = state.plugins.find((item) => item.id === 'strata.script')
  const [language, setLanguage] = useState<(typeof languages)[number]>('python')
  const [name, setName] = useState('draft')
  const [prefix, setPrefix] = useState('')
  const [source, setSource] = useState('')
  const [scriptId, setScriptId] = useState('')
  const [result, setResult] = useState<ScriptResult | null>(null)

  async function check() {
    setResult(await workbench(JSON.stringify({ op: 'empty' })))
  }

  async function save() {
    const fields = scriptId ? { id: scriptId } : { language, name }
    const next = await sendSource(scriptId ? 'edit' : 'create', fields, source)
    if (typeof next.id === 'string') setScriptId(next.id)
    setResult(next)
  }

  async function ask(op: 'diagnose' | 'highlight' | 'complete') {
    if (!scriptId) {
      setResult(await workbench(JSON.stringify({ op: 'empty' })))
      return
    }
    const payload = op === 'complete' ? { op, id: scriptId, prefix } : { op, id: scriptId }
    setResult(await workbench(JSON.stringify(payload)))
  }

  const running = runningPhase(plugin)
  const presets = running && result?.enabled ? result.presets ?? '—' : '—'
  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.scriptsTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.scriptsBody}</p>
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Badge variant='outline'>
          {copy.scriptsPresets} {presets}
        </Badge>
        <Badge variant={running ? 'default' : 'secondary'}>
          {running ?? copy.scriptsIdle}
        </Badge>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.scriptsBody}</AlertDescription>
        </Alert>
      )}

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>{copy.scriptsTitle}</CardTitle>
        </CardHeader>
        <CardContent className='flex flex-col gap-4'>
          <div className='flex flex-wrap gap-2'>
            {languages.map((item) => (
              <Button
                key={item}
                type='button'
                size='sm'
                variant={language === item ? 'default' : 'outline'}
                onClick={() => setLanguage(item)}
              >
                {item}
              </Button>
            ))}
          </div>

          <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.scriptsName}</span>
              <Input value={name} onChange={(event) => setName(event.target.value)} />
            </label>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.scriptsPrefix}</span>
              <Input value={prefix} onChange={(event) => setPrefix(event.target.value)} />
            </label>
          </div>

          <label className='flex flex-col gap-1.5 text-sm'>
            <span className='font-medium'>{copy.scriptsSource}</span>
            <Textarea
              value={source}
              onChange={(event) => setSource(event.target.value)}
              className='ws-mono min-h-48'
            />
          </label>

          <div className='flex flex-wrap gap-2'>
            <Button type='button' variant='outline' onClick={() => void check()}>{copy.scriptsCheck}</Button>
            <Button type='button' onClick={() => void save()}>{copy.scriptsSave}</Button>
            <Button type='button' variant='outline' onClick={() => void ask('diagnose')}>{copy.scriptsDiagnose}</Button>
            <Button type='button' variant='outline' onClick={() => void ask('highlight')}>{copy.scriptsHighlight}</Button>
            <Button type='button' variant='outline' onClick={() => void ask('complete')}>{copy.scriptsComplete}</Button>
          </div>

          {result ? <pre className='ws-pre ws-mono'>{JSON.stringify(result, null, 2)}</pre> : null}
        </CardContent>
      </Card>
    </section>
  )
}
