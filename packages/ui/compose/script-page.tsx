import { useEffect, useState } from 'react'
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
import { runningPhase, wholeNumber } from './api'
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
  if (!response.ok) return { ok: false, code: 'host_error' }
  return response.json().catch(() => ({ ok: false, code: 'invalid_response' }))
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
    if (last.enabled === false || last.ok === false || (!end && last.pending !== true)) return last
    part += 1
  }
  return last
}

function decodeOutput(encoded: string) {
  try {
    return new TextDecoder().decode(Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0)))
  } catch {
    return ''
  }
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

  const [busy, setBusy] = useState(false)
  const [active, setActive] = useState(false)
  const [debugging, setDebugging] = useState(false)
  const [line, setLine] = useState('1')
  const [saved, setSaved] = useState('')
  const [presetCount, setPresetCount] = useState<number>()
  const running = runningPhase(plugin)
  const presets = running ? presetCount ?? '—' : '—'
  const breakpoint = wholeNumber(line, 1, source.split('\n').length)
  const current = !!scriptId && source === saved
  const ready = running === 'running' && !busy
  const canRun = ready && current && active && !debugging

  useEffect(() => {
    setScriptId('')
    setSaved('')
    setActive(false)
    setDebugging(false)
    setResult(null)
    setPresetCount(undefined)
  }, [plugin?.pid])

  function newScript() {
    setSource('')
    setSaved('')
    setName('draft')
    setScriptId('')
    setLine('1')
    setResult(null)
  }

  async function request(op: string) {
    if (busy) return
    setBusy(true)
    try {
      const payload = op === 'empty' || ['debug-step', 'debug-continue', 'debug-stop'].includes(op)
        ? { op }
        : { op, id: scriptId,
            ...(op === 'complete' ? { prefix } : {}),
            ...(op === 'trigger' ? { kind: 'manual' } : {}),
            ...(op === 'debug-start' ? { line: breakpoint } : {}) }
      const next = op === 'save'
        ? await sendSource(scriptId ? 'edit' : 'create', scriptId ? { id: scriptId } : { language, name }, source)
        : await workbench(JSON.stringify(payload))
      setResult(next)
      if (typeof next.presets === 'number') setPresetCount(next.presets)
      if (next.ok === false || next.error || !next.enabled) return
      if (op === 'save' && !next.pending && (scriptId || next.id)) {
        setScriptId(next.id ?? scriptId)
        setSaved(source)
      }
      if (typeof next.scriptEnabled === 'boolean') setActive(next.scriptEnabled)
      if (op.startsWith('debug-')) setDebugging(next.state === 'paused')
      if (op === 'disable-script') setDebugging(false)
    } catch {
      setResult({ ok: false, code: 'host_unavailable' })
    } finally {
      setBusy(false)
    }
  }

  const output = result?.output ? decodeOutput(result.output) : ''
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
          <AlertDescription>{copy.pluginInstructions}</AlertDescription>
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
                disabled={busy || !!scriptId}
                onClick={() => setLanguage(item)}
              >
                {item}
              </Button>
            ))}
          </div>

          <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.scriptsName}</span>
              <Input disabled={busy || !!scriptId} value={name} onChange={(event) => setName(event.target.value)} />
            </label>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.scriptsPrefix}</span>
              <Input value={prefix} onChange={(event) => setPrefix(event.target.value)} />
            </label>
          </div>

          <div className='flex flex-col gap-1.5 text-sm'>
            <span className='font-medium'>{copy.scriptsSource}</span>
            <div className='ws-vscode'>
              <div className='ws-vscode-bar'>
                <span className='ws-vscode-tab'>
                  {name || 'draft'}.{language === 'python' ? 'py' : language === 'typescript' ? 'ts' : 'js'}
                </span>
                <span>{language} · AppContainer Sandbox</span>
              </div>
              <div className='ws-vscode-body'>
                <div className='ws-vscode-gutter' aria-hidden='true'>
                  {Array.from({ length: Math.max(8, source.split('\n').length) }, (_, idx) => idx + 1).join('\n')}
                </div>
                <Textarea
                  aria-label={copy.scriptsSource}
                  disabled={busy || active}
                  value={source}
                  onChange={(event) => setSource(event.target.value)}
                  className='ws-vscode-editor ws-mono'
                />
              </div>
              <div className='ws-vscode-status'>
                <span>Ln {Math.max(1, source.split('\n').length)}, Col 1 · Spaces: 2</span>
                <span>UTF-8 · LF · {language}</span>
              </div>
            </div>
          </div>

          <div className='flex flex-wrap gap-2'>
            <Button type='button' variant='outline' disabled={busy} onClick={() => void request('empty')}>{copy.scriptsCheck}</Button>
            <Button type='button' disabled={!ready || active || !source.trim() || !name.trim() || current} onClick={() => void request('save')}>{copy.scriptsSave}</Button>
            <Button type='button' variant='outline' disabled={!ready || !current} onClick={() => void request('diagnose')}>{copy.scriptsDiagnose}</Button>
            <Button type='button' variant='outline' disabled={!ready || !current} onClick={() => void request('highlight')}>{copy.scriptsHighlight}</Button>
            <Button type='button' variant='outline' disabled={!ready || !current} onClick={() => void request('complete')}>{copy.scriptsComplete}</Button>
            <Button type='button' variant='outline' disabled={busy || active || !current} onClick={newScript}>{copy.scriptsNew}</Button>
          </div>
          <p className='text-sm text-muted-foreground'>{result?.toolsReady === false ? copy.scriptMissing : copy.scriptsInstructions}</p>
          <div className='flex flex-wrap items-center gap-2'>
            {current ? <Badge variant='outline'>{copy.scriptsSaved} · {scriptId}</Badge> : null}
            <Button type='button' disabled={!ready || !current} onClick={() => void request(active ? 'disable-script' : 'enable-script')}>
              {active ? copy.scriptsDisable : copy.scriptsEnable}
            </Button>
            <Button type='button' disabled={!canRun} onClick={() => void request('run')}>{copy.scriptsRun}</Button>
            <Button type='button' variant='outline' disabled={!canRun} onClick={() => void request('trigger')}>{copy.scriptsTrigger}</Button>
            <label className='flex items-center gap-2 text-sm'>{copy.scriptsLine}
              <Input className='w-20' inputMode='numeric' value={line} disabled={busy || debugging} onChange={(event) => setLine(event.target.value)} />
            </label>
            <Button type='button' variant='outline' disabled={!canRun || !breakpoint} onClick={() => void request('debug-start')}>{copy.scriptsDebug}</Button>
            {debugging ? <>
              <Button type='button' disabled={!ready} onClick={() => void request('debug-step')}>{copy.scriptsStep}</Button>
              <Button type='button' disabled={!ready} onClick={() => void request('debug-continue')}>{copy.scriptsContinue}</Button>
              <Button type='button' variant='outline' disabled={!ready} onClick={() => void request('debug-stop')}>{copy.scriptsStop}</Button>
            </> : null}
          </div>

          {result?.ok === false || result?.error ? (
            <p role='alert'>{result.code === 'toolchain_missing' ? copy.scriptsMissing : copy.scriptsFailed}</p>
          ) : null}
          {output ? <div role='status'>{copy.scriptsOutput}<pre className='ws-pre ws-mono'>{output}</pre></div> : null}
          {result ? <pre className='ws-pre ws-mono'>{JSON.stringify(result, null, 2)}</pre> : null}
        </CardContent>
      </Card>
    </section>
  )
}
