// 保持纳秒、序号与字节计数为原始十进制串。缺席、受限与零值分别校验，不接收未知或隐私字段。
const U64_MAX = '18446744073709551615'
const I64_MAX = 9223372036854775807n

export const PULSE_STORAGE_STATES = [
  'pending',
  'saved',
  'live_only',
  'failed',
  'gap',
  'unknown',
] as const

export const DISK_WARN_CODES = [
  'winstrata_logical_high',
  'drive_critical',
  'drive_warning',
  'smart_predict_failure',
  'wear_high',
  'temp_high',
  'volume_free_low',
] as const

export type PulseStorageState = (typeof PULSE_STORAGE_STATES)[number]
export type DiskWarnCode = (typeof DISK_WARN_CODES)[number]
export type DiskOsWriteState = 'ok' | 'inaccessible' | 'unsupported'
export type DiskSmartWriteState = 'ok' | 'cached' | 'inaccessible' | 'unsupported'

export type DiskIds = { sourcePid: number; pulsePid: number }

export type DiskOsWrite = {
  state: DiskOsWriteState
  value: string | null
}

export type DiskSmartWrite = {
  state: DiskSmartWriteState
  value: string | null
}

export type DiskPulseSummary = {
  storage: PulseStorageState
  measured: number
  cached: number
  unavailable: number
}

export type DiskSnapshotSummary = {
  drives: number
  volumes: number
  volTotalBytes: string
  volFreeBytes: string
  smartCached: boolean
  wsLogicalBytes: string
  hybridBytes: string
  vaultLocked: boolean
  osWrite: DiskOsWrite
  smartWrite: DiskSmartWrite
  maxTempC: number | null
  maxWearPct: number | null
  warnCodes: DiskWarnCode[]
}

export type DiskStorageSummary = {
  captureUsageBytes: string
  captureArmedBytes: string
  capturePending: boolean
  logsUsageBytes: string
  logsArmedBytes: string
  logsPending: boolean
  pending: boolean
  hasProposal: boolean
}

export type DiskPreview = DiskIds & {
  requests: number
  diskSequence: string
  diskSampledNs: string
  pulseSequence: string
  pulseSampledNs: string
  checkedNs: string
  pulse: DiskPulseSummary
  disk: DiskSnapshotSummary
  storage: DiskStorageSummary
}

const TOP_KEYS = [
  'sourcePid',
  'pulsePid',
  'requests',
  'diskSequence',
  'diskSampledNs',
  'pulseSequence',
  'pulseSampledNs',
  'checkedNs',
  'pulse',
  'disk',
  'storage',
] as const

const PULSE_KEYS = ['storage', 'measured', 'cached', 'unavailable'] as const

const DISK_KEYS = [
  'drives',
  'volumes',
  'volTotalBytes',
  'volFreeBytes',
  'smartCached',
  'wsLogicalBytes',
  'hybridBytes',
  'vaultLocked',
  'osWrite',
  'smartWrite',
  'maxTempC',
  'maxWearPct',
  'warnCodes',
] as const

const WRITE_KEYS = ['state', 'value'] as const

const STORAGE_KEYS = [
  'captureUsageBytes',
  'captureArmedBytes',
  'capturePending',
  'logsUsageBytes',
  'logsArmedBytes',
  'logsPending',
  'pending',
  'hasProposal',
] as const

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v)

const exactKeys = (obj: Record<string, unknown>, allowed: readonly string[]) => {
  const keys = Object.keys(obj)
  return keys.length === allowed.length && allowed.every((k) => Object.prototype.hasOwnProperty.call(obj, k))
}

const uint = (s: unknown): s is string =>
  typeof s === 'string' && /^(0|[1-9]\d{0,19})$/.test(s) && (s.length < 20 || s <= U64_MAX)

const positive = (s: unknown): s is string => uint(s) && s !== '0'

const instant = (s: unknown): s is string => uint(s) && BigInt(s) <= I64_MAX

const intIn = (n: unknown, min: number, max: number): n is number =>
  typeof n === 'number' && Number.isInteger(n) && n >= min && n <= max

export function diskPreview(value: unknown, ids: DiskIds): DiskPreview | null {
  if (!ids || !intIn(ids.sourcePid, 1, 0xffffffff) || !intIn(ids.pulsePid, 1, 0xffffffff) ||
      ids.sourcePid === ids.pulsePid || !isRecord(value) || !exactKeys(value, TOP_KEYS)) return null
  if (value.sourcePid !== ids.sourcePid || value.pulsePid !== ids.pulsePid ||
      !intIn(value.requests, 1, 16) ||
      !positive(value.diskSequence) || !instant(value.diskSampledNs) ||
      !positive(value.pulseSequence) || !instant(value.pulseSampledNs) ||
      !instant(value.checkedNs)) return null

  const { pulse, disk, storage } = value
  if (!isRecord(pulse) || !exactKeys(pulse, PULSE_KEYS) ||
      typeof pulse.storage !== 'string' || !(PULSE_STORAGE_STATES as readonly string[]).includes(pulse.storage) ||
      !intIn(pulse.measured, 0, 8) || !intIn(pulse.cached, 0, 2) || !intIn(pulse.unavailable, 0, 8) ||
      pulse.measured + pulse.cached + pulse.unavailable !== 8) return null

  if (!isRecord(disk) || !exactKeys(disk, DISK_KEYS) ||
      !intIn(disk.drives, 0, 64) || !intIn(disk.volumes, 0, 64) ||
      !uint(disk.volTotalBytes) || !uint(disk.volFreeBytes) ||
      BigInt(disk.volFreeBytes) > BigInt(disk.volTotalBytes) ||
      typeof disk.smartCached !== 'boolean' ||
      !uint(disk.wsLogicalBytes) || !uint(disk.hybridBytes) ||
      typeof disk.vaultLocked !== 'boolean') return null

  const { osWrite, smartWrite } = disk
  if (!isRecord(osWrite) || !exactKeys(osWrite, WRITE_KEYS) ||
      typeof osWrite.state !== 'string' || !['ok', 'inaccessible', 'unsupported'].includes(osWrite.state)) return null
  if (osWrite.state === 'ok' ? !uint(osWrite.value) : osWrite.value !== null) return null

  if (!isRecord(smartWrite) || !exactKeys(smartWrite, WRITE_KEYS) ||
      typeof smartWrite.state !== 'string' ||
      !['ok', 'cached', 'inaccessible', 'unsupported'].includes(smartWrite.state)) return null
  if (smartWrite.state === 'ok' || smartWrite.state === 'cached'
    ? !uint(smartWrite.value)
    : smartWrite.value !== null) return null

  if (disk.maxTempC !== null && !intIn(disk.maxTempC, -100, 300)) return null
  if (disk.maxWearPct !== null && !intIn(disk.maxWearPct, 0, 100)) return null

  if (!Array.isArray(disk.warnCodes) || disk.warnCodes.length > DISK_WARN_CODES.length) return null
  const seenWarns = new Set<string>()
  for (const code of disk.warnCodes) {
    if (typeof code !== 'string' || !(DISK_WARN_CODES as readonly string[]).includes(code) || seenWarns.has(code)) {
      return null
    }
    seenWarns.add(code)
  }

  // captureArmedBytes / logsArmedBytes 按 u64 >= 1 校验：多次推迟告警后 armed 可超过单次阈值上限 1e15。
  if (!isRecord(storage) || !exactKeys(storage, STORAGE_KEYS) ||
      !uint(storage.captureUsageBytes) || !positive(storage.captureArmedBytes) ||
      typeof storage.capturePending !== 'boolean' ||
      !uint(storage.logsUsageBytes) || !positive(storage.logsArmedBytes) ||
      typeof storage.logsPending !== 'boolean' ||
      typeof storage.pending !== 'boolean' ||
      storage.pending !== (storage.capturePending || storage.logsPending) ||
      typeof storage.hasProposal !== 'boolean') return null

  return value as DiskPreview
}
