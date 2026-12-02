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
import { copyFor } from './copy'
import { useHost } from './shell'
import type { TagResult } from './types'

const kinds = ['event', 'packet', 'file', 'process', 'software', 'registry', 'system'] as const
const bases = ['observed', 'inferred', 'unknown'] as const

async function tagApply(payload: string): Promise<TagResult> {
  const response = await fetch('/command', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ command: 'tag-apply', payload }),
  })
  return response.json().catch(() => ({}))
}

export function TagPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const plugin = state.plugins.find((item) => item.id === 'strata.tag')
  const [kind, setKind] = useState<(typeof kinds)[number]>('event')
  const [subject, setSubject] = useState('')
  const [reason, setReason] = useState('')
  const [source, setSource] = useState('')
  const [confidence, setConfidence] = useState('')
  const [evidence, setEvidence] = useState('')
  const [attribution, setAttribution] = useState<(typeof bases)[number]>('observed')
  const [packet, setPacket] = useState('')
  const [result, setResult] = useState<TagResult | null>(null)

  async function apply() {
    const body: Record<string, unknown> = {
      kind,
      subject,
      reason,
      source,
      confidence,
      evidence,
      attribution,
    }
    if (kind === 'packet' && packet.trim() !== '') body.packet = Number(packet)
    setResult(await tagApply(JSON.stringify(body)))
  }

  const running =
    plugin?.enabled === true &&
    (plugin.availability === 'running' || plugin.availability === 'paused')

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.tagsTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.tagsBody}</p>
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Badge variant='outline'>{copy.tagsSafety}</Badge>
        <Badge variant={running ? 'default' : 'secondary'}>
          {running ? plugin?.availability ?? 'ready' : copy.tagsIdle}
        </Badge>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.tagsBody}</AlertDescription>
        </Alert>
      )}

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>{copy.tagsTitle}</CardTitle>
        </CardHeader>
        <CardContent className='flex flex-col gap-4'>
          <div className='flex flex-col gap-2'>
            <span className='text-sm font-medium'>{copy.tagsKind}</span>
            <div className='flex flex-wrap gap-2'>
              {kinds.map((item) => (
                <Button
                  key={item}
                  type='button'
                  size='sm'
                  variant={kind === item ? 'default' : 'outline'}
                  onClick={() => setKind(item)}
                >
                  {item}
                </Button>
              ))}
            </div>
          </div>

          <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.tagsSubject}</span>
              <Input value={subject} onChange={(event) => setSubject(event.target.value)} />
            </label>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.tagsReason}</span>
              <Input value={reason} onChange={(event) => setReason(event.target.value)} />
            </label>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.tagsSource}</span>
              <Input value={source} onChange={(event) => setSource(event.target.value)} />
            </label>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.tagsConfidence}</span>
              <Input value={confidence} onChange={(event) => setConfidence(event.target.value)} />
            </label>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.tagsEvidence}</span>
              <Input value={evidence} onChange={(event) => setEvidence(event.target.value)} />
            </label>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.tagsPacket}</span>
              <Input
                value={packet}
                onChange={(event) => setPacket(event.target.value)}
                disabled={kind !== 'packet'}
              />
            </label>
          </div>

          <div className='flex flex-col gap-2'>
            <span className='text-sm font-medium'>{copy.tagsAttribution}</span>
            <div className='flex flex-wrap gap-2'>
              {bases.map((item) => (
                <Button
                  key={item}
                  type='button'
                  size='sm'
                  variant={attribution === item ? 'default' : 'outline'}
                  onClick={() => setAttribution(item)}
                >
                  {item}
                </Button>
              ))}
            </div>
          </div>

          <div>
            <Button type='button' onClick={() => void apply()}>{copy.tagsApply}</Button>
          </div>
          {result ? <pre className='ws-pre ws-mono'>{JSON.stringify(result, null, 2)}</pre> : null}
        </CardContent>
      </Card>
    </section>
  )
}
