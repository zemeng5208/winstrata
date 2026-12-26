import { useState } from 'react'
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip as ChartTooltip, XAxis, YAxis } from 'recharts'
import { Alert, AlertDescription } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../vendor/shadcn-admin/src/components/ui/dialog'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { formatBytes, normalizeUiStyle, postCommand, runningPhase, wholeNumber } from './api'
import { copyFor, resolveLanguage } from './copy'
import { DiskReading } from './disk-reading'
import { HoldConfirmButton } from './moments'
import { useHost, useRefreshState } from './shell'

type Proposal = {
  id: string
  deletable: { category: string; segment: number }[]
  logs: string[]
  held: unknown[]
}

export function StoragePage() {
  const state = useHost()
  const current = state.storageSummary
  const policy = [state.selectedRoot, current?.capture?.first, current?.capture?.repeat,
    current?.logs?.first, current?.logs?.repeat]
  const [notice, setNotice] = useState<string | null>(null)
  return <StorageEditor key={JSON.stringify(policy)} notice={notice} setNotice={setNotice} />
}

function StorageEditor({ notice, setNotice }: {
  notice: string | null
  setNotice: (message: string | null) => void
}) {
  const state = useHost()
  const refreshState = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const comp = state.compression ?? null
  const uiStyle = normalizeUiStyle(state.uiStyle)
  const cardKind =
    state.theme === 'black-acrylic' || (state.theme === 'liquid-glass' && uiStyle.glassPreset === '5B')
      ? 'dark'
      : 'light'
  const plugin = state.plugins.find((item) => item.id === 'strata.storage')
  const current = state.storageSummary
  const capture = current?.capture
  const logs = current?.logs
  const [captureFirst, setCaptureFirst] = useState(String(capture?.first ?? ''))
  const [captureRepeat, setCaptureRepeat] = useState(String(capture?.repeat ?? ''))
  const [logFirst, setLogFirst] = useState(String(logs?.first ?? ''))
  const [logRepeat, setLogRepeat] = useState(String(logs?.repeat ?? ''))
  const [selection, setSelection] = useState('')
  const [proposal, setProposal] = useState<Proposal | null>(null)
  const [confirmOpen, setConfirmOpen] = useState(false)
  const [busy, setBusy] = useState(false)
  const measured = !!capture && !!logs
  const canPropose = measured && state.protection?.locked === false
  const reviewed = canPropose && proposal?.id === current?.proposal ? proposal : null
  const count = reviewed ? reviewed.deletable.length + reviewed.logs.length : 0
  const canConfirm = !busy && count > 0

  async function send(command: string, args: Record<string, unknown> = {}) {
    setBusy(true)
    setNotice(null)
    setProposal(null)
    setConfirmOpen(false)
    try {
      const result = await postCommand<Partial<Proposal> & { deleted?: boolean; code?: string }>({ command, ...args })
      if (!result.ok) {
        setNotice(copy.storageRetry)
      } else if (command === 'storage-propose') {
        const preview = result.data
        if (preview.id && Array.isArray(preview.deletable) && Array.isArray(preview.logs) && Array.isArray(preview.held)) {
          setProposal(preview as Proposal)
        } else {
          setNotice(copy.storageRetry)
        }
      } else if (command === 'storage-confirm') {
        setNotice(result.data.deleted ? copy.storageDeleted : copy.storageRetry)
      } else if (command === 'storage-configure') {
        setNotice(result.data.code === 'configured' ? copy.storageSaved : copy.storageRetry)
      }
      await refreshState()
    } finally {
      setBusy(false)
    }
  }

  function save() {
    const values = [captureFirst, captureRepeat, logFirst, logRepeat]
    if (values.some((v) => wholeNumber(v, 1, 1e15) === undefined)) {
      setNotice(copy.invalidThreshold)
      return
    }
    void send('storage-configure', {
      capture_first: Number(captureFirst),
      capture_repeat: Number(captureRepeat),
      log_first: Number(logFirst),
      log_repeat: Number(logRepeat),
    })
  }

  function propose() {
    const ids = selection.split(',').map((item) => item.trim()).filter(Boolean)
    void send('storage-propose', { payload: JSON.stringify({ op: 'selection', ids }) })
  }

  function confirm() {
    if (canConfirm && reviewed) void send('storage-confirm', { proposal: reviewed.id, confirm: true })
  }

  const running = runningPhase(plugin)
  const chartData = measured ? [
    { name: 'Capture', usage: capture.usage, armed: capture.armed },
    { name: 'Logs', usage: logs.usage, armed: logs.armed },
  ] : []

  const targets = reviewed ? [
    ...reviewed.deletable.map((entry) => entry.category + ' #' + entry.segment),
    ...reviewed.logs,
  ].join(', ') : ''

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.storageTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.storageBody}</p>
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Badge variant='outline'>{current?.storage ?? (state.selectedRoot ? copy.unobserved : copy.storageIdle)}</Badge>
        <Badge variant={current?.pending ? 'destructive' : 'secondary'}>
          {!measured ? copy.unobserved : current?.pending ? copy.storagePending : copy.storageQuiet}
        </Badge>
        <Badge variant={running ? 'default' : 'secondary'}>
          {running ?? copy.storagePlugin}
        </Badge>
      </div>

      {notice || state.protection?.locked ? (
        <Alert>
          <AlertDescription>{notice ?? copy.unlockFirst}</AlertDescription>
        </Alert>
      ) : null}

      <DiskReading zh={zh} />

      {/* Zstandard 1.6.0 + Structured Log Dictionary Live Compression Telemetry (Plan 064/065) */}
      <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
        <CardHeader className='pb-0'>
          <div className='flex flex-wrap items-center justify-between gap-2'>
            <div>
              <CardTitle className='text-base'>
                {zh ? 'Zstandard (RFC 8878) 自动日志压缩存储引擎' : 'Zstandard (RFC 8878) Automatic Log Compression Engine'}
              </CardTitle>
              <p className='text-xs text-muted-foreground mt-0.5'>
                {zh
                  ? '全量结构化日志在 AES-256-GCM 加密前自动经内置字典帧 (WSD1) 与标准帧 (WSZ1) 无损压缩，零膨胀、防压缩炸弹'
                  : 'All structured logs compress losslessly via built-in dictionary (WSD1) & standard (WSZ1) frames prior to AES-256-GCM sealing'}
              </p>
            </div>
            <div className='flex flex-wrap items-center gap-1.5'>
              <span className='ws-badge-green ws-mono'>{comp?.algorithm ?? 'zstd-1.6+dict-v1'}</span>
              <span className='ws-badge-blue ws-mono'>L{comp?.level ?? 6}</span>
            </div>
          </div>
        </CardHeader>
        <CardContent className='flex flex-col gap-3'>
          <div className='grid grid-cols-2 gap-2.5 sm:grid-cols-4'>
            <div className='ws-sub-pill p-2.5'>
              <span className='text-[10.5px] text-muted-foreground'>{zh ? '原始日志载荷' : 'Raw Log Input'}</span>
              <strong className='ws-mono text-sm'>{formatBytes(comp?.raw_bytes ?? 0)}</strong>
            </div>
            <div className='ws-sub-pill p-2.5'>
              <span className='text-[10.5px] text-muted-foreground'>{zh ? '压缩后落盘体积' : 'Compressed Stored'}</span>
              <strong className='ws-mono text-sm' style={{ color: '#2563eb' }}>{formatBytes(comp?.stored_bytes ?? 0)}</strong>
            </div>
            <div className='ws-sub-pill p-2.5'>
              <span className='text-[10.5px] text-muted-foreground'>{zh ? '累计节省空间' : 'Space Saved'}</span>
              <strong className='ws-mono text-sm' style={{ color: '#10b981' }}>
                {formatBytes(comp?.saved_bytes ?? 0)} ({(comp?.saved_percent ?? 0).toFixed(1)}%)
              </strong>
            </div>
            <div className='ws-sub-pill p-2.5'>
              <span className='text-[10.5px] text-muted-foreground'>{zh ? '压缩记录 / 原样跳过' : 'Compressed / Raw'}</span>
              <strong className='ws-mono text-sm'>
                {(comp?.compressed_records ?? 0).toLocaleString()} / {(comp?.raw_records ?? 0).toLocaleString()}
              </strong>
            </div>
          </div>
          <div className='flex items-center gap-3'>
            <div className='ws-anim-bar flex-1' style={{ height: 7 }}>
              <div
                className='ws-anim-bar-fill'
                style={{
                  width: `${Math.max(4, Math.min(100, Math.round(comp?.saved_percent ?? 0)))}%`,
                  background: 'linear-gradient(90deg,#10b981,#0ea5e9,#2563eb)',
                }}
              />
            </div>
            <span className='ws-mono text-xs text-muted-foreground shrink-0'>
              {zh ? `压缩节省 ${(comp?.saved_percent ?? 0).toFixed(1)}%` : `${(comp?.saved_percent ?? 0).toFixed(1)}% saved`}
            </span>
          </div>
        </CardContent>
      </Card>

      <div className='grid grid-cols-1 gap-4 lg:grid-cols-2'>
        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>{copy.storageChartTitle}</CardTitle>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div className='grid grid-cols-1 gap-2 text-sm sm:grid-cols-2'>
              <div>
                <div className='text-xs text-muted-foreground'>{copy.storageUsage}</div>
                <div className='ws-mono font-medium'>
                  {formatBytes(capture?.usage)} / {formatBytes(logs?.usage)}
                </div>
              </div>
              <div>
                <div className='text-xs text-muted-foreground'>{copy.storageArmed}</div>
                <div className='ws-mono font-medium'>
                  {formatBytes(capture?.armed)} / {formatBytes(logs?.armed)}
                </div>
              </div>
              <div>
                <div className='text-xs text-muted-foreground'>{copy.storageCrossed}</div>
                <div className='ws-mono font-medium'>
                  {capture?.crossed ?? '—'} / {logs?.crossed ?? '—'}
                </div>
              </div>
              <div>
                <div className='text-xs text-muted-foreground'>{copy.storageNext}</div>
                <div className='ws-mono font-medium'>
                  {formatBytes(capture?.next)} / {formatBytes(logs?.next)}
                </div>
              </div>
            </div>

            {measured ? <div className='h-40 w-full min-w-0'>
              <ResponsiveContainer width='100%' height={160} minWidth={1}>
                <BarChart data={chartData} margin={{ top: 8, right: 8, left: 4, bottom: 0 }}>
                  <CartesianGrid strokeDasharray='3 3' opacity={0.25} />
                  <XAxis dataKey='name' tick={{ fontSize: 11 }} />
                  <YAxis tick={{ fontSize: 11 }} tickFormatter={(v) => formatBytes(Number(v))} />
                  <ChartTooltip formatter={(v) => formatBytes(Number(v))} />
                  <Bar dataKey='usage' fill='var(--chart-1)' radius={[4, 4, 0, 0]} />
                  <Bar dataKey='armed' fill='var(--chart-2)' radius={[4, 4, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div> : null}
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>{copy.storageSave}</CardTitle>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div className='grid grid-cols-1 gap-3 sm:grid-cols-2'>
              <label className='flex flex-col gap-1 text-xs'>
                <span>{copy.storageCaptureFirst}</span>
                <Input inputMode='numeric' disabled={busy || !measured} value={captureFirst} onChange={(event) => setCaptureFirst(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span>{copy.storageCaptureRepeat}</span>
                <Input inputMode='numeric' disabled={busy || !measured} value={captureRepeat} onChange={(event) => setCaptureRepeat(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span>{copy.storageLogFirst}</span>
                <Input inputMode='numeric' disabled={busy || !measured} value={logFirst} onChange={(event) => setLogFirst(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span>{copy.storageLogRepeat}</span>
                <Input inputMode='numeric' disabled={busy || !measured} value={logRepeat} onChange={(event) => setLogRepeat(event.target.value)} />
              </label>
            </div>
            <div className='flex flex-wrap gap-2'>
              <Button type='button' size='sm' disabled={busy || !measured} onClick={save}>{copy.storageSave}</Button>
              <Button type='button' size='sm' variant='outline' disabled={busy || !capture?.pending} onClick={() => void send('storage-decline', { category: 'capture' })}>{copy.storageDeclineCapture}</Button>
              <Button type='button' size='sm' variant='outline' disabled={busy || !logs?.pending} onClick={() => void send('storage-decline', { category: 'logs' })}>{copy.storageDeclineLogs}</Button>
              <Button type='button' size='sm' variant='outline' disabled={busy} onClick={() => void send('storage-status')}>{copy.storageRefresh}</Button>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>{copy.storageProposal}</CardTitle>
        </CardHeader>
        <CardContent className='flex flex-col gap-3'>
          <div className='flex flex-wrap items-center gap-2 text-sm'>
            <Badge variant='outline'>ID: {reviewed?.id || copy.none}</Badge>
            <Badge variant='outline'>
              {copy.storageDeletable}: {reviewed ? count : '—'}
            </Badge>
            <Badge variant='outline'>
              {copy.storageHeld}: {reviewed?.held.length ?? '—'}
            </Badge>
          </div>
          {targets ? <p className='ws-mono break-all text-sm'>{targets}</p> : null}
          <label className='flex flex-col gap-1.5 text-sm max-w-lg'>
            <span>{copy.storageSelection}</span>
            <Input disabled={busy || !canPropose} value={selection} onChange={(event) => {
              setSelection(event.target.value)
              setProposal(null)
              setConfirmOpen(false)
              setNotice(null)
            }} />
          </label>
          <div className='flex flex-wrap items-center gap-2'>
            <Button type='button' variant='outline' disabled={busy || !canPropose || !selection.trim()} onClick={propose}>{copy.storagePropose}</Button>
            {uiStyle.confirmStyle === 'hold-to-confirm' ? (
              <HoldConfirmButton
                label={copy.storageHoldToConfirm}
                doneLabel={copy.storageHoldConfirmed}
                dark={cardKind === 'dark'}
                disabled={!canConfirm}
                onConfirm={confirm}
              />
            ) : (
              <Button
                type='button'
                variant='destructive'
                disabled={!canConfirm}
                onClick={() => setConfirmOpen(true)}
              >
                {copy.storageConfirm}
              </Button>
            )}
          </div>
        </CardContent>
      </Card>

      <Dialog open={confirmOpen && canConfirm} onOpenChange={setConfirmOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{copy.storageConfirmDialogTitle}</DialogTitle>
            <DialogDescription>{copy.storageConfirmDialogBody} {targets}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button type='button' variant='outline' onClick={() => setConfirmOpen(false)}>
              {copy.storageCancel}
            </Button>
            <Button type='button' variant='destructive' disabled={!canConfirm} onClick={confirm}>
              {copy.storageConfirm}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  )
}
