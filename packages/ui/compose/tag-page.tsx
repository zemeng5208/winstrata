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
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { runningPhase } from './api'
import { copyFor, resolveLanguage } from './copy'
import { StructuredDataView } from './data-viz'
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
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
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

  const running = runningPhase(plugin)

  return (
    <section className='flex flex-col gap-3'>
      <div className='ws-page-head glass ws-card-glass' data-kind={cardKind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>{copy.tagsTitle}</h1>
            <Badge variant={running ? 'default' : 'secondary'}>{running ?? copy.tagsIdle}</Badge>
            <Badge variant='outline'>{copy.tagsSafety}</Badge>
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>{copy.tagsBody}</p>
        </div>
        <Button type='button' size='sm' onClick={() => void apply()}>{copy.tagsApply}</Button>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.tagsBody}</AlertDescription>
        </Alert>
      )}

      <div className='ws-grid-tags'>
        <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
          <CardHeader className='pb-0'>
            <CardTitle className='text-base'>{zh ? '创建或附加对象标签' : 'Attach Object Tag'}</CardTitle>
            <CardDescription className='text-xs'>{zh ? '为事件、抓包、文件、进程或软件打上可追溯证据标签' : 'Attach evidence-backed tags to events, packets, files, or processes'}</CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div className='flex flex-col gap-1.5'>
              <span className='text-xs font-semibold'>{copy.tagsKind}</span>
              <div className='flex flex-wrap gap-1.5'>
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

            <div className='grid grid-cols-1 gap-2.5 md:grid-cols-2'>
              <label className='flex flex-col gap-1 text-xs'>
                <span className='font-medium'>{copy.tagsSubject}</span>
                <Input value={subject} onChange={(event) => setSubject(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span className='font-medium'>{copy.tagsReason}</span>
                <Input value={reason} onChange={(event) => setReason(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span className='font-medium'>{copy.tagsSource}</span>
                <Input value={source} onChange={(event) => setSource(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span className='font-medium'>{copy.tagsConfidence}</span>
                <Input value={confidence} onChange={(event) => setConfidence(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span className='font-medium'>{copy.tagsEvidence}</span>
                <Input value={evidence} onChange={(event) => setEvidence(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span className='font-medium'>{copy.tagsPacket}</span>
                <Input
                  value={packet}
                  onChange={(event) => setPacket(event.target.value)}
                  disabled={kind !== 'packet'}
                />
              </label>
            </div>

            <div className='flex flex-col gap-1.5'>
              <span className='text-xs font-semibold'>{copy.tagsAttribution}</span>
              <div className='flex flex-wrap gap-1.5'>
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
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
          <CardHeader className='pb-0'>
            <CardTitle className='text-base'>{zh ? '标签提交结果与语义说明' : 'Tag Result & Semantics'}</CardTitle>
            <CardDescription className='text-xs'>{zh ? '标签仅记录元数据与风险标记，不会自动提权或修改系统' : 'Tags record provenance only; never grants privileges'}</CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div className='grid grid-cols-3 gap-2'>
              <div className='ws-sub-pill p-2'>
                <span className='text-[10px] text-muted-foreground'>{zh ? '对象类别' : 'Kinds'}</span>
                <strong>{kinds.length}</strong>
              </div>
              <div className='ws-sub-pill p-2'>
                <span className='text-[10px] text-muted-foreground'>{zh ? '当前类型' : 'Selected'}</span>
                <strong className='ws-mono'>{kind}</strong>
              </div>
              <div className='ws-sub-pill p-2'>
                <span className='text-[10px] text-muted-foreground'>{zh ? '依据' : 'Basis'}</span>
                <strong className='ws-mono'>{attribution}</strong>
              </div>
            </div>
            {result ? (
              <StructuredDataView data={result} zh={zh} />
            ) : (
              <div className='ws-sub-pill p-3 text-xs text-muted-foreground'>
                {zh ? '在左侧填写目标对象与原因并点击右上角提交，响应结果将在此处可视化展示。' : 'Fill out the tag form on the left and submit to view structured output here.'}
              </div>
            )}
          </CardContent>
        </Card>
      </div>
    </section>
  )
}
