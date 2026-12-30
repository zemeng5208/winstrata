// Pure validation and shaping helpers for the U07-B `lifecycle-v1` bridge protocol.

export const CPU_CEILING = 1_000_000
export const MEM_CEILING_KIB = 4_194_304
export const IO_CEILING_BYTES_PER_SEC = 10_737_418_240
export const QUEUE_CEILING = 65_536
export const MAX_RETRIES_CEILING = 20
export const SLEEP_IDLE_CEILING_SECS = 86_400

export type PluginLifecycleState =
  | 'healthy'
  | 'sleeping'
  | 'isolated'
  | 'recovery_pending'
  | 'quarantined'

export type PluginBudgetConfig = {
  cpuPpm: number | null
  memKib: number | null
  ioBytesPerSec: number | null
  queueLimit: number | null
  maxRetries: number | null
  sleepIdleSecs: number | null
}

export type PluginLifecycleInfo = {
  id: string
  state: PluginLifecycleState
  sleeping: boolean
  bufferedEvents: number
  bufferedGaps: number
  sleptUnixNs: string | null
  sleptReason: string | null
  faultAttempts: number
  maxAttempts: number
  nextRetryMs: number | null
  lastCode: string | null
  firstFaultNs: string | null
  recoveryAttempted: boolean
  isBuiltin: boolean
}

export type PluginBudgetUsage = {
  cpuPpm: number | null
  rssKib: number | null
  ioBytesPerSec: number | null
  queueDepth: number | null
}

export type PluginLiveUsage = {
  cpuUs: string | null
  rssKiB: number | null
  peakRssKiB: number | null
  readBytes: string | null
  writeBytes: string | null
}

export type PluginLifecycleRow = {
  id: string
  name: string
  kind: string
  phase: string
  availability: string
  enabled: boolean
  pid: number | null
  lifecycle: PluginLifecycleInfo | null
  budget: PluginBudgetConfig | null
  budgetEvaluation: {
    level: 'normal' | 'warn' | 'pause' | 'sleep' | 'isolate'
    reason: string | null
    warnCount: number
    paused: boolean
    usage: PluginBudgetUsage
  }
  usage: PluginLiveUsage | null
}

export type LifecycleBudgetForm = {
  cpuPpm: string
  memKib: string
  ioBytesPerSec: string
  queueLimit: string
  maxRetries: string
  sleepIdleSecs: string
}

export function emptyBudgetForm(budget: PluginBudgetConfig | null): LifecycleBudgetForm {
  return {
    cpuPpm: budget?.cpuPpm != null ? String(budget.cpuPpm) : '',
    memKib: budget?.memKib != null ? String(budget.memKib) : '',
    ioBytesPerSec: budget?.ioBytesPerSec != null ? String(budget.ioBytesPerSec) : '',
    queueLimit: budget?.queueLimit != null ? String(budget.queueLimit) : '',
    maxRetries: budget?.maxRetries != null ? String(budget.maxRetries) : '',
    sleepIdleSecs: budget?.sleepIdleSecs != null ? String(budget.sleepIdleSecs) : '',
  }
}

function parseOptionalInt(raw: string, min: number, max: number): number | null | 'invalid' {
  const trimmed = raw.trim()
  if (trimmed === '') return null
  if (!/^\d+$/.test(trimmed)) return 'invalid'
  const num = Number(trimmed)
  if (!Number.isSafeInteger(num) || num < min || num > max) return 'invalid'
  return num
}

export function validateBudgetForm(form: LifecycleBudgetForm): {
  ok: true
  budget: PluginBudgetConfig
} | {
  ok: false
  field: keyof LifecycleBudgetForm
} {
  const cpuPpm = parseOptionalInt(form.cpuPpm, 0, CPU_CEILING)
  if (cpuPpm === 'invalid') return { ok: false, field: 'cpuPpm' }
  const memKib = parseOptionalInt(form.memKib, 0, MEM_CEILING_KIB)
  if (memKib === 'invalid') return { ok: false, field: 'memKib' }
  const ioBytesPerSec = parseOptionalInt(form.ioBytesPerSec, 0, IO_CEILING_BYTES_PER_SEC)
  if (ioBytesPerSec === 'invalid') return { ok: false, field: 'ioBytesPerSec' }
  const queueLimit = parseOptionalInt(form.queueLimit, 0, QUEUE_CEILING)
  if (queueLimit === 'invalid') return { ok: false, field: 'queueLimit' }
  const maxRetries = parseOptionalInt(form.maxRetries, 1, MAX_RETRIES_CEILING)
  if (maxRetries === 'invalid') return { ok: false, field: 'maxRetries' }
  const sleepIdleSecs = parseOptionalInt(form.sleepIdleSecs, 1, SLEEP_IDLE_CEILING_SECS)
  if (sleepIdleSecs === 'invalid') return { ok: false, field: 'sleepIdleSecs' }
  return {
    ok: true,
    budget: {
      cpuPpm,
      memKib,
      ioBytesPerSec,
      queueLimit,
      maxRetries,
      sleepIdleSecs,
    },
  }
}

export function lifecycleBadgeVariant(
  state: PluginLifecycleState | null | undefined,
): 'default' | 'secondary' | 'outline' | 'destructive' {
  switch (state) {
    case 'healthy':
      return 'default'
    case 'sleeping':
      return 'secondary'
    case 'isolated':
    case 'recovery_pending':
      return 'outline'
    case 'quarantined':
      return 'destructive'
    default:
      return 'outline'
  }
}

export function formatCounter(value: number | null | undefined, suffix = ''): string {
  if (value == null || !Number.isFinite(value)) return '—'
  return `${value.toLocaleString()}${suffix}`
}

/** Format a canonical decimal integer string (e.g. i64 nanoseconds or u64 counters) without IEEE-754 loss. */
export function formatDecimalString(raw: string | null | undefined, suffix = ''): string {
  if (raw == null || raw === '') return '—'
  if (!/^(?:0|-?[1-9]\d*)$/.test(raw)) return '—'
  try {
    return `${BigInt(raw).toLocaleString()}${suffix}`
  } catch {
    return '—'
  }
}
