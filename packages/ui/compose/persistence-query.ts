// 保持纳秒与序号为原始十进制串；客观配置标记严格白名单校验，分页游标与多读者号逐页核验。
const U64_MAX = '18446744073709551615'
const I64_MAX = 9223372036854775807n
const MAX_ROWS_TOTAL = 4096

export const PERSISTENCE_PAGE_LIMIT = 24

export const PERSISTENCE_ROW_KINDS = ['service', 'driver', 'startup', 'task'] as const
export const PERSISTENCE_FILTER_KINDS = ['all', 'service', 'driver', 'startup', 'task'] as const
export const PERSISTENCE_FLAGS = [
  'auto_start',
  'non_system_path',
  'unquoted_spaces',
  'config_unavailable',
  'exit_nonzero',
  'binary_absent',
  'disabled',
  'partial_read',
  'machine_scope',
] as const

export const SERVICES_COVERAGES = ['complete', 'active_only', 'partial'] as const
export const STARTUP_COVERAGES = ['windows', 'host_files', 'partial'] as const

export type PersistenceRowKind = (typeof PERSISTENCE_ROW_KINDS)[number]
export type PersistenceFilterKind = (typeof PERSISTENCE_FILTER_KINDS)[number]
export type PersistenceFlag = (typeof PERSISTENCE_FLAGS)[number]
export type ServicesCoverage = (typeof SERVICES_COVERAGES)[number]
export type StartupCoverage = (typeof STARTUP_COVERAGES)[number]

export type PersistenceIds = {
  securityPid: number
  servicesPid: number | null
  startupPid: number | null
}

export type PersistenceCounts = {
  services: number
  drivers: number
  startup: number
  tasks: number
  flagged: number
}

export type PersistenceRow = {
  kind: PersistenceRowKind
  id: string
  name: string
  state: string
  detail: string
  path: string | null
  origin: string | null
  scope: string | null
  principal: string | null
  flags: PersistenceFlag[]
}

export type PersistencePage = {
  sample: string
  reader?: number
  requests?: number
  servicesPid: number | null
  startupPid: number | null
  securityPid: number
  servicesSequence: string | null
  servicesSampledNs: string | null
  servicesCoverage: ServicesCoverage | null
  startupSequence: string | null
  startupSampledNs: string | null
  startupCoverage: StartupCoverage | null
  checkedNs: string
  partial: boolean
  counts: PersistenceCounts
  kind: PersistenceFilterKind
  flaggedOnly: boolean
  total: number
  matched: number
  offset: number
  nextOffset: number | null
  rows: PersistenceRow[]
}

export type PersistenceOpenCommand = {
  command: 'shared-persistence'
  op: 'open'
  securityPid: number
  servicesPid: number | null
  startupPid: number | null
  kind: PersistenceFilterKind
}

export type PersistencePageCommand = {
  command: 'shared-persistence'
  op: 'page'
  securityPid: number
  servicesPid: number | null
  startupPid: number | null
  sample: string
  kind: PersistenceFilterKind
  flaggedOnly: boolean
  offset: number
  reader?: number
}

export type PersistenceClearCommand = {
  command: 'shared-persistence'
  op: 'clear'
  securityPid: number
  servicesPid: number | null
  startupPid: number | null
  sample: string
  reader?: number
}

const REQUIRED_PAGE_KEYS = [
  'sample',
  'servicesPid',
  'startupPid',
  'securityPid',
  'servicesSequence',
  'servicesSampledNs',
  'servicesCoverage',
  'startupSequence',
  'startupSampledNs',
  'startupCoverage',
  'checkedNs',
  'partial',
  'counts',
  'kind',
  'flaggedOnly',
  'total',
  'matched',
  'offset',
  'nextOffset',
  'rows',
] as const

const COUNTS_KEYS = ['services', 'drivers', 'startup', 'tasks', 'flagged'] as const

const ROW_KEYS = [
  'kind',
  'id',
  'name',
  'state',
  'detail',
  'path',
  'origin',
  'scope',
  'principal',
  'flags',
] as const

const encoder = new TextEncoder()

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v)

const hasOwn = (obj: Record<string, unknown>, key: string) =>
  Object.prototype.hasOwnProperty.call(obj, key)

const exactKeys = (obj: Record<string, unknown>, allowed: readonly string[]) => {
  const keys = Object.keys(obj)
  return keys.length === allowed.length && allowed.every((k) => hasOwn(obj, k))
}

const intIn = (n: unknown, min: number, max: number): n is number =>
  typeof n === 'number' && Number.isInteger(n) && n >= min && n <= max

const uint = (s: unknown): s is string =>
  typeof s === 'string' && /^(0|[1-9]\d{0,19})$/.test(s) && (s.length < 20 || s <= U64_MAX)

const positive = (s: unknown): s is string => uint(s) && s !== '0'

const positiveInstant = (s: unknown): s is string => positive(s) && BigInt(s) <= I64_MAX

const cleanText = (s: unknown, allowEmpty = false): s is string =>
  typeof s === 'string' && (allowEmpty || s.length > 0) && !/[\x00-\x1f\x7f]/.test(s)

const validSampleId = (s: unknown): s is string =>
  cleanText(s) && encoder.encode(s).length <= 80

export function validPersistenceIds(ids: PersistenceIds | null | undefined): ids is PersistenceIds {
  if (!ids || !intIn(ids.securityPid, 1, 0xffffffff)) return false
  if (ids.servicesPid !== null && !intIn(ids.servicesPid, 1, 0xffffffff)) return false
  if (ids.startupPid !== null && !intIn(ids.startupPid, 1, 0xffffffff)) return false
  if (ids.servicesPid === null && ids.startupPid === null) return false
  const present = [ids.securityPid, ids.servicesPid, ids.startupPid].filter((v): v is number => v !== null)
  return new Set(present).size === present.length
}

export function kindAllowedForIds(ids: PersistenceIds, kind: PersistenceFilterKind): boolean {
  if (!(PERSISTENCE_FILTER_KINDS as readonly string[]).includes(kind)) return false
  if ((kind === 'service' || kind === 'driver') && ids.servicesPid === null) return false
  if ((kind === 'startup' || kind === 'task') && ids.startupPid === null) return false
  return true
}

// op:"open" 严格固定 6 键，不含 reader，且 flaggedOnly 恒以 false 启动。
export function persistenceOpenRequest(
  ids: PersistenceIds,
  kind: PersistenceFilterKind,
): PersistenceOpenCommand | null {
  if (!validPersistenceIds(ids) || !kindAllowedForIds(ids, kind)) return null
  return {
    command: 'shared-persistence',
    op: 'open',
    securityPid: ids.securityPid,
    servicesPid: ids.servicesPid,
    startupPid: ids.startupPid,
    kind,
  }
}

export function persistencePageRequest(
  ids: PersistenceIds,
  sample: string,
  kind: PersistenceFilterKind,
  flaggedOnly: boolean,
  offset: number,
  reader?: number,
): PersistencePageCommand | null {
  if (!validPersistenceIds(ids) || !validSampleId(sample) || !kindAllowedForIds(ids, kind) ||
      typeof flaggedOnly !== 'boolean' || !intIn(offset, 0, MAX_ROWS_TOTAL)) return null
  if (reader !== undefined && !intIn(reader, 1, 16)) return null
  const base: PersistencePageCommand = {
    command: 'shared-persistence',
    op: 'page',
    securityPid: ids.securityPid,
    servicesPid: ids.servicesPid,
    startupPid: ids.startupPid,
    sample,
    kind,
    flaggedOnly,
    offset,
  }
  if (reader !== undefined) base.reader = reader
  return base
}

export function persistenceClearRequest(
  ids: PersistenceIds,
  sample: string,
  reader?: number,
): PersistenceClearCommand | null {
  if (!validPersistenceIds(ids) || !validSampleId(sample)) return null
  if (reader !== undefined && !intIn(reader, 1, 16)) return null
  const base: PersistenceClearCommand = {
    command: 'shared-persistence',
    op: 'clear',
    securityPid: ids.securityPid,
    servicesPid: ids.servicesPid,
    startupPid: ids.startupPid,
    sample,
  }
  if (reader !== undefined) base.reader = reader
  return base
}

function categoryCount(counts: PersistenceCounts, kind: PersistenceFilterKind, total: number): number {
  switch (kind) {
    case 'all': return total
    case 'service': return counts.services
    case 'driver': return counts.drivers
    case 'startup': return counts.startup
    case 'task': return counts.tasks
  }
}

export type ExpectedPageQuery = {
  kind?: PersistenceFilterKind
  flaggedOnly?: boolean
  offset?: number
}

export function persistencePage(
  value: unknown,
  ids: PersistenceIds,
  expected?: ExpectedPageQuery,
  previous?: PersistencePage | null,
): PersistencePage | null {
  if (!validPersistenceIds(ids) || !isRecord(value)) return null

  const hasReader = hasOwn(value, 'reader')
  const hasRequests = hasOwn(value, 'requests')
  if (hasReader !== hasRequests) return null
  const allowedKeys = hasReader ? [...REQUIRED_PAGE_KEYS, 'reader', 'requests'] : REQUIRED_PAGE_KEYS
  if (!exactKeys(value, allowedKeys)) return null

  if (!validSampleId(value.sample) ||
      value.securityPid !== ids.securityPid ||
      value.servicesPid !== ids.servicesPid ||
      value.startupPid !== ids.startupPid ||
      !positiveInstant(value.checkedNs) ||
      typeof value.partial !== 'boolean') return null

  let reader: number | undefined
  let requests: number | undefined
  if (hasReader) {
    if (!intIn(value.requests, 2, 16) || !intIn(value.reader, 1, value.requests)) return null
    reader = value.reader
    requests = value.requests
  }

  if (ids.servicesPid === null) {
    if (value.servicesSequence !== null || value.servicesSampledNs !== null || value.servicesCoverage !== null) {
      return null
    }
  } else {
    if (!positive(value.servicesSequence) || !positiveInstant(value.servicesSampledNs) ||
        typeof value.servicesCoverage !== 'string' ||
        !(SERVICES_COVERAGES as readonly string[]).includes(value.servicesCoverage)) {
      return null
    }
  }

  if (ids.startupPid === null) {
    if (value.startupSequence !== null || value.startupSampledNs !== null || value.startupCoverage !== null) {
      return null
    }
  } else {
    if (!positive(value.startupSequence) || !positiveInstant(value.startupSampledNs) ||
        typeof value.startupCoverage !== 'string' ||
        !(STARTUP_COVERAGES as readonly string[]).includes(value.startupCoverage)) {
      return null
    }
  }

  const rawCounts = value.counts
  if (!isRecord(rawCounts) || !exactKeys(rawCounts, COUNTS_KEYS)) return null
  if (!intIn(rawCounts.services, 0, MAX_ROWS_TOTAL) ||
      !intIn(rawCounts.drivers, 0, MAX_ROWS_TOTAL) ||
      !intIn(rawCounts.startup, 0, MAX_ROWS_TOTAL) ||
      !intIn(rawCounts.tasks, 0, MAX_ROWS_TOTAL) ||
      !intIn(rawCounts.flagged, 0, MAX_ROWS_TOTAL)) return null
  const counts = rawCounts as PersistenceCounts
  if (ids.servicesPid === null && (counts.services !== 0 || counts.drivers !== 0)) return null
  if (ids.startupPid === null && (counts.startup !== 0 || counts.tasks !== 0)) return null

  if (!intIn(value.total, 0, MAX_ROWS_TOTAL)) return null
  if (counts.services + counts.drivers + counts.startup + counts.tasks !== value.total) return null
  if (counts.flagged > value.total) return null

  if (typeof value.kind !== 'string' || !kindAllowedForIds(ids, value.kind as PersistenceFilterKind)) return null
  const kind = value.kind as PersistenceFilterKind
  if (typeof value.flaggedOnly !== 'boolean') return null
  const flaggedOnly = value.flaggedOnly

  if (!intIn(value.matched, 0, value.total)) return null
  const catTotal = categoryCount(counts, kind, value.total)
  if (!flaggedOnly) {
    if (value.matched !== catTotal) return null
  } else {
    if (kind === 'all' ? value.matched !== counts.flagged
      : value.matched > counts.flagged || value.matched > catTotal) {
      return null
    }
  }

  if (expected) {
    if (expected.kind !== undefined && kind !== expected.kind) return null
    if (expected.flaggedOnly !== undefined && flaggedOnly !== expected.flaggedOnly) return null
    if (expected.offset !== undefined && value.offset !== expected.offset) return null
  }

  if (!intIn(value.offset, 0, value.matched)) return null
  if (value.matched === 0 ? value.offset !== 0 : value.offset >= value.matched) return null

  if (!Array.isArray(value.rows) || value.rows.length > PERSISTENCE_PAGE_LIMIT) return null
  const expectedLength = Math.min(PERSISTENCE_PAGE_LIMIT, value.matched - value.offset)
  if (value.rows.length !== expectedLength) return null

  const end = value.offset + value.rows.length
  const expectedNext = end < value.matched ? end : null
  if (value.nextOffset !== expectedNext) return null

  const seenIds = new Set<string>()
  for (const row of value.rows) {
    if (!isRecord(row) || !exactKeys(row, ROW_KEYS)) return null
    if (typeof row.kind !== 'string' || !(PERSISTENCE_ROW_KINDS as readonly string[]).includes(row.kind)) {
      return null
    }
    const rowKind = row.kind as PersistenceRowKind
    if (kind !== 'all' && rowKind !== kind) return null
    if ((rowKind === 'service' || rowKind === 'driver') && ids.servicesPid === null) return null
    if ((rowKind === 'startup' || rowKind === 'task') && ids.startupPid === null) return null
    if (!cleanText(row.id) || !cleanText(row.name) || !cleanText(row.state) || !cleanText(row.detail, true)) {
      return null
    }
    for (const optionalField of [row.path, row.origin, row.scope, row.principal]) {
      if (optionalField !== null && !cleanText(optionalField, true)) return null
    }
    if (!Array.isArray(row.flags) || row.flags.length > PERSISTENCE_FLAGS.length) return null
    const seenFlags = new Set<string>()
    for (const flag of row.flags) {
      if (typeof flag !== 'string' || !(PERSISTENCE_FLAGS as readonly string[]).includes(flag) || seenFlags.has(flag)) {
        return null
      }
      seenFlags.add(flag)
    }
    if (flaggedOnly && row.flags.length === 0) return null
    const rowKey = JSON.stringify([rowKind, row.id])
    if (seenIds.has(rowKey)) return null
    seenIds.add(rowKey)
  }

  if (previous) {
    if (previous.sample !== value.sample ||
        previous.reader !== reader ||
        previous.requests !== requests ||
        previous.securityPid !== value.securityPid ||
        previous.servicesPid !== value.servicesPid ||
        previous.startupPid !== value.startupPid ||
        previous.servicesSequence !== value.servicesSequence ||
        previous.servicesSampledNs !== value.servicesSampledNs ||
        previous.servicesCoverage !== value.servicesCoverage ||
        previous.startupSequence !== value.startupSequence ||
        previous.startupSampledNs !== value.startupSampledNs ||
        previous.startupCoverage !== value.startupCoverage ||
        previous.checkedNs !== value.checkedNs ||
        previous.partial !== value.partial ||
        previous.total !== value.total ||
        previous.counts.services !== counts.services ||
        previous.counts.drivers !== counts.drivers ||
        previous.counts.startup !== counts.startup ||
        previous.counts.tasks !== counts.tasks ||
        previous.counts.flagged !== counts.flagged) {
      return null
    }
  }

  return value as PersistencePage
}
