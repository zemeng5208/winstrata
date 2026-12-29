import { useCallback, useRef, useState } from 'react'
import { AlertTriangle, Pin, RefreshCw, ShieldCheck } from 'lucide-react'
import { Alert, AlertDescription } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import { Checkbox } from '../vendor/shadcn-admin/src/components/ui/checkbox'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../vendor/shadcn-admin/src/components/ui/dialog'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { Label } from '../vendor/shadcn-admin/src/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '../vendor/shadcn-admin/src/components/ui/select'
import { Separator } from '../vendor/shadcn-admin/src/components/ui/separator'
import { postCommand } from './api'
import {
  ARCHIVE_VERBS,
  archiveErrorMessage,
  archiveStatusLabel,
  buildPinCreateRequest,
  buildPinListRequest,
  buildPinPreviewRequest,
  formatArchiveBytes,
  localMinuteToNs,
  parseArchiveReply,
  parsePinCreateResult,
  parsePinListResult,
  parsePinPreviewResult,
  type PinCreateResult,
  type PinPreviewResult,
} from './archive-query'
import { copyFor, resolveLanguage } from './copy'
import { useHost, usePrivateView, useRefreshState } from './shell'

export type PinPreviewDialogProps = {
  rootId: string
  rootLabel: string
  rootKind?: string
  triggerLabel?: string
  triggerVariant?: 'default' | 'outline' | 'secondary' | 'ghost'
  disabled?: boolean
  onCreated?: (result: PinCreateResult) => void
}

export function PinPreviewDialog({
  rootId,
  rootLabel,
  rootKind,
  triggerLabel,
  triggerVariant = 'outline',
  disabled = false,
  onCreated,
}: PinPreviewDialogProps) {
  const state = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const ready = state.storage === 'ready' && state.protection?.locked === false

  const [open, setOpen] = useState(false)
  const [depth, setDepth] = useState('1')
  const [relationKinds, setRelationKinds] = useState<string[]>(['uses_shared_file'])
  const [fromLocal, setFromLocal] = useState('')
  const [throughLocal, setThroughLocal] = useState('')
  const [expiresLocal, setExpiresLocal] = useState('')
  const [note, setNote] = useState('')
  const [acknowledged, setAcknowledged] = useState(false)
  const [preview, setPreview] = useState<PinPreviewResult | null>(null)
  const [expectedRevision, setExpectedRevision] = useState<number | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [successId, setSuccessId] = useState('')
  const controller = useRef<AbortController | null>(null)

  const cancel = useCallback(() => {
    controller.current?.abort()
    controller.current = null
  }, [])

  const reset = useCallback(() => {
    cancel()
    setOpen(false)
    setBusy(false)
    setPreview(null)
    setExpectedRevision(null)
    setAcknowledged(false)
    setNote('')
    setFromLocal('')
    setThroughLocal('')
    setExpiresLocal('')
    setError('')
    setSuccessId('')
  }, [cancel])

  usePrivateView(reset, cancel)

  const invalidatePreview = () => {
    setPreview(null)
    setAcknowledged(false)
    setError('')
    setSuccessId('')
  }

  const toggleRelationKind = (verb: string) => {
    invalidatePreview()
    setRelationKinds((prev) =>
      prev.includes(verb) ? prev.filter((item) => item !== verb) : [...prev, verb],
    )
  }

  function resolveTimes() {
    const minNs = localMinuteToNs(fromLocal, false)
    const maxNs = localMinuteToNs(throughLocal, true)
    const expiresNs = localMinuteToNs(expiresLocal, true)
    if (minNs === undefined || maxNs === undefined || expiresNs === undefined) {
      return null
    }
    return { minNs, maxNs, expiresNs }
  }

  async function runPreview() {
    if (!ready || busy) return
    const times = resolveTimes()
    if (!times) {
      setError(archiveErrorMessage('range', zh))
      return
    }
    const built = buildPinPreviewRequest({
      root_id: rootId,
      depth: Number(depth),
      relation_kinds: relationKinds,
      min_unix_ns: times.minNs,
      max_unix_ns: times.maxNs,
      expires_at_ns: times.expiresNs,
    })
    if (!built.ok) {
      setError(archiveErrorMessage(built.code, zh))
      return
    }
    const listBuilt = buildPinListRequest()
    if (!listBuilt.ok) return

    cancel()
    const task = new AbortController()
    controller.current = task
    setBusy(true)
    setError('')
    setSuccessId('')
    setPreview(null)
    setAcknowledged(false)

    try {
      const listRaw = await postCommand<unknown>(
        { command: 'archive-v1', request: listBuilt.request },
        task.signal,
      )
      if (task.signal.aborted) return
      const listParsed = listRaw.ok
        ? parseArchiveReply(listRaw.data, parsePinListResult)
        : { ok: false as const, code: listRaw.error ?? 'unavailable' }
      if (!listParsed.ok) {
        setError(archiveErrorMessage(listParsed.code, zh, listParsed.current_revision))
        if (listParsed.code === 'locked' || listParsed.code === 'unavailable') void refresh()
        return
      }

      const prevRaw = await postCommand<unknown>(
        { command: 'archive-v1', request: built.request },
        task.signal,
      )
      if (task.signal.aborted) return
      const prevParsed = prevRaw.ok
        ? parseArchiveReply(prevRaw.data, parsePinPreviewResult)
        : { ok: false as const, code: prevRaw.error ?? 'unavailable' }
      if (!prevParsed.ok) {
        setError(archiveErrorMessage(prevParsed.code, zh, prevParsed.current_revision))
        if (prevParsed.code === 'locked' || prevParsed.code === 'unavailable') void refresh()
        return
      }

      setExpectedRevision(listParsed.result.revision)
      setPreview(prevParsed.result)
    } finally {
      if (controller.current === task) {
        controller.current = null
        setBusy(false)
      }
    }
  }

  async function runCreate() {
    if (!ready || busy || !preview || expectedRevision === null || !acknowledged) return
    const times = resolveTimes()
    if (!times) {
      setError(archiveErrorMessage('range', zh))
      return
    }
    const built = buildPinCreateRequest({
      expected_revision: expectedRevision,
      preview_hash: preview.preview_hash,
      root_id: preview.root_id,
      depth: preview.depth,
      relation_kinds: relationKinds,
      min_unix_ns: times.minNs,
      max_unix_ns: times.maxNs,
      expires_at_ns: times.expiresNs,
      note,
    })
    if (!built.ok) {
      setError(archiveErrorMessage(built.code, zh))
      return
    }

    cancel()
    const task = new AbortController()
    controller.current = task
    setBusy(true)
    setError('')

    try {
      const raw = await postCommand<unknown>(
        { command: 'archive-v1', request: built.request },
        task.signal,
      )
      if (task.signal.aborted) return
      const parsed = raw.ok
        ? parseArchiveReply(raw.data, parsePinCreateResult)
        : { ok: false as const, code: raw.error ?? 'unavailable' }
      if (!parsed.ok) {
        if (parsed.code === 'stale_preview') {
          setPreview(null)
          setAcknowledged(false)
        } else if (parsed.code === 'revision_conflict' && parsed.current_revision !== undefined) {
          setExpectedRevision(parsed.current_revision)
        }
        setError(archiveErrorMessage(parsed.code, zh, parsed.current_revision))
        if (parsed.code === 'locked' || parsed.code === 'unavailable') void refresh()
        return
      }
      setExpectedRevision(parsed.result.store.revision)
      setSuccessId(parsed.result.created_pin_id)
      onCreated?.(parsed.result)
    } finally {
      if (controller.current === task) {
        controller.current = null
        setBusy(false)
      }
    }
  }

  return (
    <>
      <Button
        type='button'
        size='sm'
        variant={triggerVariant}
        disabled={disabled || !ready}
        onClick={() => {
          setError('')
          setSuccessId('')
          setOpen(true)
        }}
      >
        <Pin className='size-3.5' />
        {triggerLabel ?? copy.pinAction}
      </Button>
      <Dialog
        open={open}
        onOpenChange={(next) => {
          if (!next) reset()
          else setOpen(true)
        }}
      >
        <DialogContent className='max-w-2xl max-h-[85vh] overflow-y-auto'>
          <DialogHeader>
            <DialogTitle>{copy.pinDialogTitle}</DialogTitle>
            <DialogDescription>{copy.pinDialogSubtitle}</DialogDescription>
          </DialogHeader>

          <div className='flex flex-col gap-3 min-w-0 text-sm'>
            <div className='rounded-md border p-3 min-w-0'>
              <div className='flex flex-wrap items-center gap-2'>
                <span className='font-medium break-all'>{rootLabel}</span>
                {rootKind ? <Badge variant='secondary'>{rootKind}</Badge> : null}
              </div>
              <p className='ws-mono text-xs text-muted-foreground break-all mt-1'>{rootId}</p>
            </div>

            <div className='grid grid-cols-1 gap-3 sm:grid-cols-2'>
              <div className='grid gap-1.5 min-w-0'>
                <Label htmlFor='pin-depth'>{zh ? '关联遍历深度 (0–3)' : 'Link depth (0–3)'}</Label>
                <Select
                  value={depth}
                  disabled={busy}
                  onValueChange={(next) => {
                    invalidatePreview()
                    setDepth(next)
                  }}
                >
                  <SelectTrigger id='pin-depth' className='w-full'>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value='0'>{zh ? '0 · 仅根对象本身' : '0 · Root record only'}</SelectItem>
                    <SelectItem value='1'>{zh ? '1 · 直接关联（推荐）' : '1 · Direct links (recommended)'}</SelectItem>
                    <SelectItem value='2'>{zh ? '2 · 两层关联' : '2 · Two-hop links'}</SelectItem>
                    <SelectItem value='3'>{zh ? '3 · 三层关联（上限）' : '3 · Three-hop links (max)'}</SelectItem>
                  </SelectContent>
                </Select>
              </div>
              <div className='grid gap-1.5 min-w-0'>
                <Label htmlFor='pin-expires'>{zh ? '到期时间（留空则不自动到期）' : 'Expiry time (blank = none)'}</Label>
                <Input
                  id='pin-expires'
                  type='datetime-local'
                  disabled={busy}
                  value={expiresLocal}
                  onChange={(e) => {
                    invalidatePreview()
                    setExpiresLocal(e.target.value)
                  }}
                />
              </div>
              <div className='grid gap-1.5 min-w-0'>
                <Label htmlFor='pin-from'>{zh ? '记录起始时间（可选）' : 'Records from (optional)'}</Label>
                <Input
                  id='pin-from'
                  type='datetime-local'
                  disabled={busy}
                  value={fromLocal}
                  onChange={(e) => {
                    invalidatePreview()
                    setFromLocal(e.target.value)
                  }}
                />
              </div>
              <div className='grid gap-1.5 min-w-0'>
                <Label htmlFor='pin-through'>{zh ? '记录结束时间（可选）' : 'Records through (optional)'}</Label>
                <Input
                  id='pin-through'
                  type='datetime-local'
                  disabled={busy}
                  value={throughLocal}
                  onChange={(e) => {
                    invalidatePreview()
                    setThroughLocal(e.target.value)
                  }}
                />
              </div>
            </div>

            <div className='grid gap-1.5 min-w-0'>
              <Label>{zh ? '纳入保护的关系类型（不勾选表示允许默认关联）' : 'Relation kinds to include'}</Label>
              <div className='flex flex-wrap gap-3'>
                {ARCHIVE_VERBS.map((verb) => (
                  <label key={verb} className='flex items-center gap-2 text-xs cursor-pointer'>
                    <Checkbox
                      checked={relationKinds.includes(verb)}
                      disabled={busy}
                      onCheckedChange={() => toggleRelationKind(verb)}
                    />
                    <span className='ws-mono'>{verb}</span>
                  </label>
                ))}
              </div>
            </div>

            <div className='grid gap-1.5 min-w-0'>
              <Label htmlFor='pin-note'>{zh ? '保护备注（最多 120 字节，可选）' : 'Note (up to 120 bytes, optional)'}</Label>
              <Input
                id='pin-note'
                disabled={busy}
                autoComplete='off'
                value={note}
                placeholder={zh ? '例如：排查共用 DLL 升级问题' : 'e.g. Investigating shared DLL update'}
                onChange={(e) => setNote(e.target.value)}
              />
            </div>

            <div className='flex flex-wrap items-center gap-2'>
              <Button type='button' size='sm' variant='outline' disabled={busy || !ready} onClick={() => void runPreview()}>
                <RefreshCw className='size-3.5' />
                {copy.pinPreviewAction}
              </Button>
              <span className='text-xs text-muted-foreground'>
                {zh ? '第一步纯只读，不会写入任何磁盘文件。' : 'Step 1 is strictly read-only with zero disk writes.'}
              </span>
            </div>

            {error ? (
              <Alert variant='destructive'>
                <AlertDescription role='alert' className='break-words'>
                  {error}
                </AlertDescription>
              </Alert>
            ) : null}

            {successId ? (
              <Alert>
                <AlertDescription role='status' className='break-all'>
                  {zh ? `已创建固定保护：${successId}` : `Pin protection created: ${successId}`}
                </AlertDescription>
              </Alert>
            ) : null}

            {preview ? (
              <div className='flex flex-col gap-3 rounded-md border p-3 min-w-0'>
                <div className='flex flex-wrap items-center justify-between gap-2'>
                  <span className='font-medium flex items-center gap-1.5'>
                    <ShieldCheck className='size-4' />
                    {zh ? '只读影响预览' : 'Read-only impact preview'}
                  </span>
                  <span className='ws-mono text-xs text-muted-foreground break-all'>
                    #{expectedRevision ?? 0} · {preview.preview_hash}
                  </span>
                </div>

                <div className='grid grid-cols-2 gap-2 sm:grid-cols-4 text-xs'>
                  <div className='rounded border p-2'>
                    <div className='text-muted-foreground'>{zh ? '对象 / 关系' : 'Objects / Links'}</div>
                    <div className='font-medium ws-num mt-0.5'>
                      {preview.matched_objects} / {preview.matched_relations}
                    </div>
                  </div>
                  <div className='rounded border p-2'>
                    <div className='text-muted-foreground'>{zh ? '事件 / 分段' : 'Events / Segments'}</div>
                    <div className='font-medium ws-num mt-0.5'>
                      {preview.matched_events} / {preview.matched_segments}
                    </div>
                  </div>
                  <div className='rounded border p-2'>
                    <div className='text-muted-foreground'>{zh ? '已落盘 / 待提交' : 'Saved / Pending'}</div>
                    <div className='font-medium ws-num mt-0.5'>
                      {formatArchiveBytes(preview.saved_bytes)} / {formatArchiveBytes(preview.pending_bytes)}
                    </div>
                  </div>
                  <div className='rounded border p-2'>
                    <div className='text-muted-foreground'>{zh ? '预计保护占用' : 'Estimated size'}</div>
                    <div className='font-medium ws-num mt-0.5'>
                      {formatArchiveBytes(preview.estimated_bytes)}
                    </div>
                  </div>
                </div>

                <div className='flex flex-wrap gap-2 text-xs'>
                  <Badge variant='secondary'>
                    {zh ? `共 ${preview.total_records} 条记录` : `${preview.total_records} total records`}
                  </Badge>
                  {preview.already_pinned_overlap > 0 ? (
                    <Badge variant='outline'>
                      {zh ? `与既有保护重叠 ${preview.already_pinned_overlap} 项` : `${preview.already_pinned_overlap} already pinned`}
                    </Badge>
                  ) : null}
                  {preview.truncated ? (
                    <Badge variant='destructive'>
                      {zh ? '列表已截断（受 64 KiB 安全上限约束）' : 'Truncated (bounded by 64 KiB budget)'}
                    </Badge>
                  ) : null}
                  {preview.unauthorized_excluded > 0 ? (
                    <Badge variant='outline'>
                      {zh ? `已排除范围外 ${preview.unauthorized_excluded} 项` : `${preview.unauthorized_excluded} out-of-scope excluded`}
                    </Badge>
                  ) : null}
                </div>

                {preview.sample_items.length > 0 ? (
                  <div className='flex flex-col gap-1 max-h-36 overflow-y-auto rounded border p-2 text-xs'>
                    {preview.sample_items.map((item) => (
                      <div key={item.id} className='flex flex-wrap items-center justify-between gap-2'>
                        <span className='min-w-0 break-all'>
                          <span className='font-medium'>{item.label}</span>
                          <span className='ws-mono text-muted-foreground'> · {item.kind}</span>
                        </span>
                        <span className='flex items-center gap-1.5 shrink-0'>
                          <Badge variant={item.status === 'pending' ? 'outline' : 'secondary'}>
                            {archiveStatusLabel(item.status, zh)}
                          </Badge>
                          <span className='ws-num text-muted-foreground'>{formatArchiveBytes(item.estimated_bytes)}</span>
                        </span>
                      </div>
                    ))}
                  </div>
                ) : null}

                <Separator />

                <Alert>
                  <AlertTriangle className='size-4' />
                  <AlertDescription className='flex flex-col gap-1 text-xs'>
                    <span>{copy.pinNoticeNoRecover}</span>
                    <span>{copy.pinNoticeNoAuth}</span>
                  </AlertDescription>
                </Alert>

                <label className='flex items-start gap-2 text-xs cursor-pointer'>
                  <Checkbox
                    checked={acknowledged}
                    disabled={busy}
                    onCheckedChange={(checked) => setAcknowledged(checked === true)}
                  />
                  <span>{copy.pinNoticeAcknowledge}</span>
                </label>
              </div>
            ) : null}
          </div>

          <DialogFooter className='flex-wrap gap-2'>
            <Button type='button' size='sm' variant='outline' onClick={reset}>
              {copy.storageCancel}
            </Button>
            <Button
              type='button'
              size='sm'
              disabled={busy || !ready || !preview || expectedRevision === null || !acknowledged}
              onClick={() => void runCreate()}
            >
              <Pin className='size-3.5' />
              {copy.pinConfirmAction}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
