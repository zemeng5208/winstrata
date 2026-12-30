import { useCallback, useEffect, useState } from 'react'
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
import { Label } from '../vendor/shadcn-admin/src/components/ui/label'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { postCommand } from './api'
import type { Copy } from './copy'
import {
  type LifecycleBudgetForm,
  type PluginLifecycleRow,
  emptyBudgetForm,
  formatCounter,
  formatDecimalString,
  lifecycleBadgeVariant,
  validateBudgetForm,
} from './plugin-lifecycle-query'

type Props = {
  copy: Copy
  cardClassName: string
  cardKind: string
  onChanged: () => Promise<void>
}

export function PluginLifecyclePanel({ copy, cardClassName, cardKind, onChanged }: Props) {
  const [rows, setRows] = useState<PluginLifecycleRow[]>([])
  const [unavailable, setUnavailable] = useState(false)
  const [busyId, setBusyId] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [message, setMessage] = useState<string | null>(null)
  const [editingId, setEditingId] = useState<string | null>(null)
  const [form, setForm] = useState<LifecycleBudgetForm>(emptyBudgetForm(null))

  const load = useCallback(async () => {
    const result = await postCommand<{
      ok?: boolean
      plugins?: PluginLifecycleRow[]
      unavailable?: boolean
      code?: string
    }>({
      command: 'lifecycle-v1',
      request: { action: 'status' },
    })
    if (result.ok && Array.isArray(result.data?.plugins)) {
      setRows(result.data.plugins)
      setUnavailable(result.data.unavailable === true)
      setError(null)
    } else if (result.data?.code === 'locked') {
      setRows([])
      setUnavailable(true)
      setError(copy.unlockFirst)
    }
  }, [copy.unlockFirst])

  useEffect(() => {
    void load()
  }, [load])

  const act = useCallback(
    async (pluginId: string, request: Record<string, unknown>) => {
      setBusyId(pluginId)
      setError(null)
      setMessage(null)
      try {
        const result = await postCommand<{ ok?: boolean; code?: string }>({
          command: 'lifecycle-v1',
          request,
        })
        if (result.ok && result.data?.ok) {
          setMessage(copy.lifecycleUpdated)
          await load()
          await onChanged()
        } else {
          setError(`${copy.lifecycleActionFailed} (${result.data?.code ?? result.error ?? 'error'})`)
        }
      } finally {
        setBusyId(null)
      }
    },
    [copy.lifecycleActionFailed, copy.lifecycleUpdated, load, onChanged],
  )

  const openEditor = (row: PluginLifecycleRow) => {
    setEditingId(row.id)
    setForm(emptyBudgetForm(row.budget))
    setError(null)
    setMessage(null)
  }

  const saveBudget = async () => {
    if (!editingId) return
    const checked = validateBudgetForm(form)
    if (!checked.ok) {
      setError(`${copy.lifecycleInvalidBudget}: ${checked.field}`)
      return
    }
    await act(editingId, {
      action: 'set_budget',
      plugin: editingId,
      budget: checked.budget,
    })
  }

  const editingRow = editingId ? rows.find((row) => row.id === editingId) ?? null : null

  return (
    <Card className={cardClassName} data-kind={cardKind}>
      <CardHeader className='pb-2'>
        <div className='flex flex-wrap items-center justify-between gap-2'>
          <div>
            <CardTitle className='text-base'>{copy.lifecycleTitle}</CardTitle>
            <CardDescription className='text-xs'>{copy.lifecycleBody}</CardDescription>
          </div>
          <Button type='button' size='sm' variant='outline' onClick={() => void load()}>
            {copy.dashboardRefresh}
          </Button>
        </div>
      </CardHeader>
      <CardContent className='flex flex-col gap-3'>
        {error ? (
          <Alert variant='destructive'>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        ) : message ? (
          <Alert>
            <AlertDescription>{message}</AlertDescription>
          </Alert>
        ) : null}

        {unavailable || rows.length === 0 ? (
          <p className='text-xs text-muted-foreground'>{copy.lifecycleInactive}</p>
        ) : (
          <div className='overflow-x-auto'>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{copy.lifecycleColPlugin}</TableHead>
                  <TableHead>{copy.lifecycleColState}</TableHead>
                  <TableHead>{copy.lifecycleColUsage}</TableHead>
                  <TableHead>{copy.lifecycleColBudget}</TableHead>
                  <TableHead>{copy.lifecycleColActions}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {rows.map((row) => {
                  const lc = row.lifecycle
                  const isBusy = busyId === row.id
                  const isInProcess =
                    row.id === 'strata.registry' ||
                    row.id === 'strata.env' ||
                    row.id === 'strata.trace'
                  const canSleep = row.enabled && row.phase === 'running' && !lc?.sleeping && !isInProcess
                  const canWake = row.enabled && lc?.sleeping === true
                  const canReset =
                    lc != null &&
                    (lc.state === 'isolated' ||
                      lc.state === 'recovery_pending' ||
                      lc.state === 'quarantined' ||
                      row.phase === 'faulted')
                  return (
                    <TableRow key={row.id}>
                      <TableCell>
                        <div className='text-xs font-medium'>{row.name}</div>
                        <div className='ws-mono text-[11px] text-muted-foreground'>
                          {row.id} · {row.phase}
                        </div>
                      </TableCell>
                      <TableCell>
                        <div className='flex flex-wrap items-center gap-1'>
                          <Badge variant={lifecycleBadgeVariant(lc?.state)}>
                            {lc?.state ?? 'healthy'}
                          </Badge>
                          {lc?.sleeping ? (
                            <span className='text-[11px] text-muted-foreground'>
                              {copy.lifecycleBuffered}: {lc.bufferedEvents}
                            </span>
                          ) : null}
                          {lc && lc.faultAttempts > 0 ? (
                            <span className='text-[11px] text-muted-foreground'>
                              {lc.faultAttempts}/{lc.maxAttempts}
                            </span>
                          ) : null}
                          {row.budgetEvaluation.paused ? (
                            <Badge variant='destructive'>{copy.lifecycleBudgetPaused}</Badge>
                          ) : row.budgetEvaluation.level === 'warn' ? (
                            <Badge variant='outline'>{copy.lifecycleBudgetWarn}</Badge>
                          ) : null}
                        </div>
                      </TableCell>
                      <TableCell className='ws-mono text-[11px]'>
                        <div>RSS: {formatCounter(row.usage?.rssKiB, ' KiB')}</div>
                        <div>CPU: {formatDecimalString(row.usage?.cpuUs, ' µs')}</div>
                        <div>IO: {formatCounter(row.budgetEvaluation.usage.ioBytesPerSec, ' B/s')}</div>
                      </TableCell>
                      <TableCell className='ws-mono text-[11px]'>
                        {row.budget ? (
                          <div>
                            {row.budget.memKib != null ? `M≤${row.budget.memKib} ` : ''}
                            {row.budget.cpuPpm != null ? `C≤${row.budget.cpuPpm} ` : ''}
                            {row.budget.queueLimit != null ? `Q≤${row.budget.queueLimit} ` : ''}
                            {row.budget.sleepIdleSecs != null ? `S=${row.budget.sleepIdleSecs}s` : copy.lifecycleAutoSleepOff}
                          </div>
                        ) : (
                          <span className='text-muted-foreground'>{copy.lifecycleAutoSleepOff}</span>
                        )}
                      </TableCell>
                      <TableCell>
                        <div className='flex flex-wrap items-center gap-1'>
                          {canSleep ? (
                            <Button
                              type='button'
                              size='sm'
                              variant='outline'
                              disabled={isBusy}
                              onClick={() => void act(row.id, { action: 'sleep', plugin: row.id })}
                            >
                              {copy.lifecycleSleep}
                            </Button>
                          ) : null}
                          {canWake ? (
                            <Button
                              type='button'
                              size='sm'
                              variant='outline'
                              disabled={isBusy}
                              onClick={() => void act(row.id, { action: 'wake', plugin: row.id })}
                            >
                              {copy.lifecycleWake}
                            </Button>
                          ) : null}
                          {canReset ? (
                            <Button
                              type='button'
                              size='sm'
                              variant='outline'
                              disabled={isBusy}
                              onClick={() =>
                                void act(row.id, { action: 'reset_fault', plugin: row.id })
                              }
                            >
                              {copy.lifecycleResetFault}
                            </Button>
                          ) : null}
                          <Button
                            type='button'
                            size='sm'
                            variant='ghost'
                            disabled={isBusy}
                            onClick={() => openEditor(row)}
                          >
                            {copy.lifecycleEditBudget}
                          </Button>
                        </div>
                      </TableCell>
                    </TableRow>
                  )
                })}
              </TableBody>
            </Table>
          </div>
        )}

        {editingRow ? (
          <div className='flex flex-col gap-3 rounded-md border p-3'>
            <div className='flex items-center justify-between gap-2'>
              <div className='text-xs font-medium'>
                {copy.lifecycleEditBudget}: {editingRow.name} ({editingRow.id})
              </div>
              <Button type='button' size='sm' variant='ghost' onClick={() => setEditingId(null)}>
                {copy.close}
              </Button>
            </div>
            <div className='grid grid-cols-1 gap-2 sm:grid-cols-3'>
              <div className='flex flex-col gap-1'>
                <Label htmlFor='lc-cpu' className='text-[11px]'>CPU (ppm ≤ 1000000)</Label>
                <Input
                  id='lc-cpu'
                  value={form.cpuPpm}
                  onChange={(e) => setForm((f) => ({ ...f, cpuPpm: e.target.value }))}
                />
              </div>
              <div className='flex flex-col gap-1'>
                <Label htmlFor='lc-mem' className='text-[11px]'>RSS (KiB ≤ 4194304)</Label>
                <Input
                  id='lc-mem'
                  value={form.memKib}
                  onChange={(e) => setForm((f) => ({ ...f, memKib: e.target.value }))}
                />
              </div>
              <div className='flex flex-col gap-1'>
                <Label htmlFor='lc-io' className='text-[11px]'>IO (B/s)</Label>
                <Input
                  id='lc-io'
                  value={form.ioBytesPerSec}
                  onChange={(e) => setForm((f) => ({ ...f, ioBytesPerSec: e.target.value }))}
                />
              </div>
              <div className='flex flex-col gap-1'>
                <Label htmlFor='lc-queue' className='text-[11px]'>Queue (≤ 65536)</Label>
                <Input
                  id='lc-queue'
                  value={form.queueLimit}
                  onChange={(e) => setForm((f) => ({ ...f, queueLimit: e.target.value }))}
                />
              </div>
              <div className='flex flex-col gap-1'>
                <Label htmlFor='lc-retries' className='text-[11px]'>Max retries (1–20)</Label>
                <Input
                  id='lc-retries'
                  value={form.maxRetries}
                  onChange={(e) => setForm((f) => ({ ...f, maxRetries: e.target.value }))}
                />
              </div>
              <div className='flex flex-col gap-1'>
                <Label htmlFor='lc-sleep' className='text-[11px]'>
                  {copy.lifecycleAutoSleepLabel}
                </Label>
                <Input
                  id='lc-sleep'
                  placeholder={copy.lifecycleAutoSleepOff}
                  value={form.sleepIdleSecs}
                  onChange={(e) => setForm((f) => ({ ...f, sleepIdleSecs: e.target.value }))}
                />
              </div>
            </div>
            <div className='flex flex-wrap items-center gap-2'>
              <Button
                type='button'
                size='sm'
                disabled={busyId === editingRow.id}
                onClick={() => void saveBudget()}
              >
                {copy.lifecycleSaveBudget}
              </Button>
              <Button
                type='button'
                size='sm'
                variant='outline'
                disabled={busyId === editingRow.id}
                onClick={() =>
                  void act(editingRow.id, { action: 'clear_budget', plugin: editingRow.id })
                }
              >
                {copy.lifecycleClearBudget}
              </Button>
            </div>
          </div>
        ) : null}
      </CardContent>
    </Card>
  )
}
