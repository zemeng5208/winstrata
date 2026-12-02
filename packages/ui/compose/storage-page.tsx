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
import { formatBytes } from './api'
import { copyFor } from './copy'
import { HoldConfirmButton } from './moments'
import { normalizeUiStyle } from './api'
import { useHost } from './shell'
import type { StorageResult } from './types'

async function storageCommand(body: Record<string, unknown>): Promise<StorageResult> {
  const response = await fetch('/command', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  })
  return response.json().catch(() => ({}))
}

export function StoragePage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const uiStyle = normalizeUiStyle(state.uiStyle)
  const cardKind =
    state.theme === 'black-acrylic' || (state.theme === 'liquid-glass' && uiStyle.glassPreset === '5B')
      ? 'dark'
      : 'light'
  const plugin = state.plugins.find((item) => item.id === 'strata.storage')
  const [captureFirst, setCaptureFirst] = useState('1000000000')
  const [captureRepeat, setCaptureRepeat] = useState('1000000000')
  const [logFirst, setLogFirst] = useState('2000000000')
  const [logRepeat, setLogRepeat] = useState('500000000')
  const [selection, setSelection] = useState('')
  const [result, setResult] = useState<StorageResult | null>(null)
  const [confirmOpen, setConfirmOpen] = useState(false)

  const current = result ?? state.storageSummary

  async function refresh() {
    setResult(await storageCommand({ command: 'storage-status' }))
  }

  async function save() {
    setResult(
      await storageCommand({
        command: 'storage-configure',
        capture_first: Number(captureFirst),
        capture_repeat: Number(captureRepeat),
        log_first: Number(logFirst),
        log_repeat: Number(logRepeat),
      }),
    )
  }

  async function decline(category: 'capture' | 'logs') {
    setResult(await storageCommand({ command: 'storage-decline', category }))
  }

  async function propose() {
    const ids = selection
      .split(',')
      .map((item) => item.trim())
      .filter(Boolean)
    setResult(
      await storageCommand({
        command: 'storage-propose',
        payload: JSON.stringify({ op: 'selection', ids }),
      }),
    )
  }

  async function confirm() {
    if (!current?.id) return
    setResult(
      await storageCommand({
        command: 'storage-confirm',
        proposal: current.id,
        confirm: true,
      }),
    )
    setConfirmOpen(false)
  }

  const running =
    plugin?.enabled === true &&
    (plugin.availability === 'running' || plugin.availability === 'paused')
  const capture = current?.capture
  const logs = current?.logs

  const chartData = [
    { name: 'Capture', usage: capture?.usage ?? 0, armed: capture?.armed ?? 0 },
    { name: 'Logs', usage: logs?.usage ?? 0, armed: logs?.armed ?? 0 },
  ]

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.storageTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.storageBody}</p>
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Badge variant='outline'>{current?.storage ?? copy.storageIdle}</Badge>
        <Badge variant={current?.pending ? 'destructive' : 'secondary'}>
          {current?.pending ? copy.storagePending : copy.storageQuiet}
        </Badge>
        <Badge variant={running ? 'default' : 'secondary'}>
          {running ? plugin?.availability ?? 'ready' : copy.storagePlugin}
        </Badge>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.storageBody}</AlertDescription>
        </Alert>
      )}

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
                  {capture?.crossed ?? 0} / {logs?.crossed ?? 0}
                </div>
              </div>
              <div>
                <div className='text-xs text-muted-foreground'>{copy.storageNext}</div>
                <div className='ws-mono font-medium'>
                  {formatBytes(capture?.next)} / {formatBytes(logs?.next)}
                </div>
              </div>
            </div>

            <div className='h-40 w-full'>
              <ResponsiveContainer width='100%' height='100%'>
                <BarChart data={chartData} margin={{ top: 8, right: 8, left: 4, bottom: 0 }}>
                  <CartesianGrid strokeDasharray='3 3' opacity={0.25} />
                  <XAxis dataKey='name' tick={{ fontSize: 11 }} />
                  <YAxis tick={{ fontSize: 11 }} />
                  <ChartTooltip />
                  <Bar dataKey='usage' fill='var(--chart-1)' radius={[4, 4, 0, 0]} />
                  <Bar dataKey='armed' fill='var(--chart-2)' radius={[4, 4, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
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
                <Input value={captureFirst} onChange={(event) => setCaptureFirst(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span>{copy.storageCaptureRepeat}</span>
                <Input value={captureRepeat} onChange={(event) => setCaptureRepeat(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span>{copy.storageLogFirst}</span>
                <Input value={logFirst} onChange={(event) => setLogFirst(event.target.value)} />
              </label>
              <label className='flex flex-col gap-1 text-xs'>
                <span>{copy.storageLogRepeat}</span>
                <Input value={logRepeat} onChange={(event) => setLogRepeat(event.target.value)} />
              </label>
            </div>
            <div className='flex flex-wrap gap-2'>
              <Button type='button' size='sm' onClick={() => void save()}>{copy.storageSave}</Button>
              <Button type='button' size='sm' variant='outline' onClick={() => void decline('capture')}>{copy.storageDeclineCapture}</Button>
              <Button type='button' size='sm' variant='outline' onClick={() => void decline('logs')}>{copy.storageDeclineLogs}</Button>
              <Button type='button' size='sm' variant='outline' onClick={() => void refresh()}>{copy.storageRefresh}</Button>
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
            <Badge variant='outline'>ID: {current?.id || copy.none}</Badge>
            <Badge variant='outline'>
              {copy.storageDeletable}: {current?.deletable?.length ?? 0}
            </Badge>
            <Badge variant='outline'>
              {copy.storageHeld}: {current?.held?.length ?? 0}
            </Badge>
          </div>
          <label className='flex flex-col gap-1.5 text-sm max-w-lg'>
            <span>{copy.storageSelection}</span>
            <Input value={selection} onChange={(event) => setSelection(event.target.value)} />
          </label>
          <div className='flex flex-wrap items-center gap-2'>
            <Button type='button' variant='outline' onClick={() => void propose()}>{copy.storagePropose}</Button>
            {uiStyle.confirmStyle === 'hold-to-confirm' ? (
              <HoldConfirmButton
                label={copy.storageHoldToConfirm}
                doneLabel={copy.storageHoldConfirmed}
                dark={cardKind === 'dark'}
                disabled={!current?.id}
                onConfirm={() => void confirm()}
              />
            ) : (
              <Button
                type='button'
                variant='destructive'
                disabled={!current?.id}
                onClick={() => setConfirmOpen(true)}
              >
                {copy.storageConfirm}
              </Button>
            )}
          </div>
        </CardContent>
      </Card>

      <Dialog open={confirmOpen} onOpenChange={setConfirmOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{copy.storageConfirmDialogTitle}</DialogTitle>
            <DialogDescription>{copy.storageConfirmDialogBody}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button type='button' variant='outline' onClick={() => setConfirmOpen(false)}>
              {copy.storageCancel}
            </Button>
            <Button type='button' variant='destructive' onClick={() => void confirm()}>
              {copy.storageConfirm}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  )
}
