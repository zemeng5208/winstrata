// 时间输入只接受完整的本地分钟。游标和原始纳秒、序号从不经过 JS 浮点数。
export type Filters = { text: string; kind: string; source: string; from: string; through: string }
export const blank: Filters = { text: '', kind: '', source: '', from: '', through: '' }
export type Step = 'first' | 'last' | { previous: string } | { next: string }
export type Edges = { previous: string | null; next: string | null }

export type PulsePage = Edges & {
  snapshot: string
  commit: string
  series: string
  tail?: { count: number; gap: boolean; blocked: boolean }
  points: { unix_ns: string; value: string; pending?: boolean }[]
}

type Provenance = { source: string; confidence: string; evidence: string }
type Identity = { id: string; label: string; kind: string }
type Hit = Identity & {
  sources: string[]
  matched_fields: string[]
  provenance: Provenance
  event_count: number
  ambiguous_device: boolean
  relation_count: number
}
export type ObjectPage = Edges & {
  snapshot: string
  commit: string
  result: {
    hits: Hit[]
    elapsed_us: number
    missing_sources: string[]
    unauthorized_excluded: number
  }
}
type Observation = {
  kind: 'observation'
  event_type: string
  attribution: { kind: string; evidence?: string }
  completeness: { kind: string; reason?: string }
}
type Gap = { kind: 'gap'; reason: string; range?: { first: string; last: string } }
export type EventPage = Edges & {
  events: {
    source: { device: string; provider: string; epoch: string }
    sequence: string
    time: { unix_ns: string; precision_ns?: string }
    record: Observation | Gap
  }[]
}
export type Detail = {
  profile: Identity & { provenance: Provenance[]; attributes: string; missing_sources: string[]; ambiguous_device: boolean }
  graph: {
    nodes: Identity[]
    edges: { from: string; to: string; kind: string }[]
    truncated: boolean
  }
  history: EventPage
}

function minute(raw: string, end: boolean) {
  if (!raw) return null
  if (!/^\d{4}-\d\d-\d\dT\d\d:\d\d$/.test(raw)) return undefined
  const date = new Date(raw)
  const parts = [date.getFullYear(), date.getMonth() + 1, date.getDate(), date.getHours(), date.getMinutes()]
  if (!raw.split(/[-T:]/).every((value, i) => Number(value) === parts[i])) return undefined
  const ns = BigInt(date.getTime()) * 1_000_000n + (end ? 59_999_999_999n : 0n)
  return BigInt.asIntN(64, ns) === ns ? ns : undefined
}

export function openRequest(filters: Filters) {
  const text = filters.text.trim()
  const kind = filters.kind.trim() || null
  const source = filters.source.trim() || null
  const encoder = new TextEncoder()
  for (const [field, max] of [[text, 128], [source, 256], [kind, 256]] as const) {
    if (field && (/\p{Cc}/u.test(field) || encoder.encode(field).length > max)) return 'length'
  }
  const from = minute(filters.from, false)
  const through = minute(filters.through, true)
  if (from === undefined || through === undefined ||
      (from !== null && through !== null && from > through)) return 'range'
  return {
    action: 'open' as const, text, kind, source, limit: 24,
    min_unix_ns: from?.toString() ?? null, max_unix_ns: through?.toString() ?? null,
  }
}

export function eventTime(raw: string, language: string) {
  const ns = BigInt(raw)
  const fraction = ((ns % 1_000_000_000n) + 1_000_000_000n) % 1_000_000_000n
  const instant = new Date(Number((ns - fraction) / 1_000_000n))
  return instant.toLocaleString(language, {
    year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit',
    second: '2-digit', hourCycle: 'h23',
  }) + '.' + fraction.toString().padStart(9, '0')
}
