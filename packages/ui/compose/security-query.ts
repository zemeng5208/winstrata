export type SecurityItem = {
  kind: 'posture' | 'policy' | 'cert' | 'acl' | 'module'
  id: string
  title: string
  state: string
  detail: string
}

export type SecuritySample = {
  securityPid: number
  sourcePid: number | null
  requests: number
  observedNs: string
  processSequence: string | null
  sampledNs: string | null
  source: string
  partial: boolean
  items: SecurityItem[]
}

// 路径有可能重名，PID 也会被复用。模块 ID 包含启动时刻，显示名不用作身份。
function identity(row: SecurityItem) {
  switch (row.kind) {
    case 'acl': return JSON.stringify([row.kind, row.title])
    case 'module': return JSON.stringify([row.kind, row.id, row.detail])
    default: return JSON.stringify([row.kind, row.id])
  }
}

const positive = (n: unknown) => typeof n === 'string' && /^[1-9][0-9]{0,19}$/.test(n)

export function validSecuritySample(value: SecuritySample, securityPid: number, sourcePid: number | null, pathCount: number) {
  if (!value || value.securityPid !== securityPid || value.sourcePid !== sourcePid ||
      !positive(value.observedNs) || !['windows_security_reg+token+fs', 'linux_reserve'].includes(value.source) ||
      typeof value.partial !== 'boolean' || !Number.isInteger(value.requests) ||
      value.requests < 1 || value.requests > 16 ||
      !Array.isArray(value.items) || value.items.length > 512 || !value.items.length) return false
  if (sourcePid === null ? value.sampledNs !== null || value.processSequence !== null
    : !positive(value.sampledNs) || !positive(value.processSequence)) return false

  let modules = 0
  let paths = 0
  const ids = new Set<string>()
  for (const item of value.items) {
    if (!item || !['posture', 'policy', 'cert', 'acl', 'module'].includes(item.kind) ||
        ![item.id, item.title, item.state, item.detail].every((v) => typeof v === 'string') ||
        !item.id || !item.title || !item.state) return false
    if (item.kind === 'module' && (sourcePid === null || ++modules > 32 ||
        !/^[1-9]\d*@[1-9]\d*$/.test(item.id) || !item.detail)) return false
    if (item.kind === 'acl') paths++
    ids.add(identity(item))
  }
  return paths === pathCount && ids.size === value.items.length
}

export type SecurityRow = {
  key: string
  item: SecurityItem
  previous?: SecurityItem
  change: 'new' | 'changed' | 'missing' | null
}

export function compareSecurity(current: SecuritySample, previous: SecuritySample | null): SecurityRow[] {
  const comparable = previous && current.securityPid === previous.securityPid &&
    current.sourcePid === previous.sourcePid && current.source === previous.source
  const before = new Map((comparable ? previous.items : []).map((item) => [identity(item), item]))
  const rows: SecurityRow[] = []
  for (const item of current.items) {
    const key = identity(item)
    const old = before.get(key)
    before.delete(key)
    const change = !comparable ? null : !old ? 'new'
      : old.state !== item.state || old.detail !== item.detail ? 'changed' : null
    rows.push({ key, item, previous: old, change })
  }
  // 两次检查之间的事无法推断。没有再次观测到的条目仍保留上次的来源。
  for (const [key, item] of before) rows.push({ key, item, previous: item, change: 'missing' })
  return rows.sort((a, b) => Number(!!b.change) - Number(!!a.change))
}
