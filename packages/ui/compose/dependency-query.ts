import type { SharedSample } from './activity-program'

type Choices = {
  sourcePid: number
  dependencyPid: number
  requests?: number
  paths: string[]
  partial: boolean
  sequence: string
  sampledNs: string
}
type Detail = { logicalBytes: string; allocatedBytes: string | null; pids: number[] }
export type ProgramList = Choices & {
  details?: { appsPid: number; partial: boolean; byPath: Map<string, Detail> }
}

const natural = (n: unknown) => typeof n === 'string' && /^(0|[1-9]\d{0,19})$/.test(n) &&
  (n.length < 20 || n <= '18446744073709551615')
const positive = (n: unknown) => natural(n) && n !== '0'
const validPath = (s: unknown) => typeof s === 'string' && s.length > 0 && !/[\x00-\x1f\x7f]/.test(s)

export function programChoices(
  value: unknown, sourcePid: number, dependencyPid: number, appsPid: number | null,
): ProgramList | null {
  const pair = value as { list: Choices; activity: SharedSample }
  const list = appsPid === null ? value as Choices : pair?.list
  if (!list || list.sourcePid !== sourcePid || list.dependencyPid !== dependencyPid ||
      !positive(list.sequence) || !positive(list.sampledNs) || typeof list.partial !== 'boolean' ||
      !Array.isArray(list.paths) || list.paths.length > 128 || !list.paths.every(validPath)) return null
  const { requests, paths, sequence, sampledNs, partial } = list
  const selected = new Set(paths)
  if (selected.size !== paths.length || (requests !== undefined &&
      (!Number.isInteger(requests) || requests < 1 || requests > 16))) return null
  const result = { sourcePid, dependencyPid, requests, paths, sequence, sampledNs, partial }
  if (appsPid === null) return result

  const view = pair.activity
  if (!view || view.appsPid !== appsPid || view.sourcePid !== sourcePid ||
      view.sequence !== sequence || view.sampledNs !== sampledNs ||
      requests === undefined || requests < 2 || view.requests !== requests ||
      typeof view.partial !== 'boolean' || !Array.isArray(view.programs) || view.programs.length > 128) return null
  // 只保留两侧完整路径都匹配的字段。短名、别名和其他目录中的同名程序不能靠名称推断。
  const images = new Set<string>()
  const seen = new Set<number>()
  const byPath = new Map<string, Detail>()
  for (const item of view.programs) {
    if (!item || !validPath(item.image) || images.has(item.image) || !natural(item.logicalBytes) ||
        (item.allocatedBytes !== null && !natural(item.allocatedBytes)) || !Array.isArray(item.processes) ||
        !item.processes.length || item.processes.length + seen.size > 128) return null
    images.add(item.image)
    const pids: number[] = []
    for (const proc of item.processes) {
      if (!proc || !Number.isInteger(proc.pid) || proc.pid < 1 || proc.pid > 0xffffffff ||
          seen.has(proc.pid) || !positive(proc.startedNs)) return null
      seen.add(proc.pid)
      pids.push(proc.pid)
    }
    if (selected.has(item.image)) {
      byPath.set(item.image, { logicalBytes: item.logicalBytes, allocatedBytes: item.allocatedBytes, pids })
    }
  }
  return { ...result, details: { appsPid, partial: view.partial || byPath.size < paths.length, byPath } }
}

// 宿主逐页核验。只有来源、时间、序号和页位置都连续，才展示同一批次的结果。
export const DEPENDENCY_STARTUP_COVERAGES = ['unavailable', 'partial', 'windows', 'host_files'] as const
export type DependencyStartupCoverage = (typeof DEPENDENCY_STARTUP_COVERAGES)[number]

export type FileState = 'missing' | 'present' | 'unknown' | null
export type DependencyRow =
  | { kind: 'image'; app: number; observed: number; nameCollision: boolean }
  | { kind: 'process'; id: number; app: number; pid: number; startedNs: string | null; partial: boolean }
  | { kind: 'module'; id: number; name: string; users: number[]; shared: boolean; nameCollision: boolean; runtimeHint: string | null; localFile: FileState; processes: number[] }
  | { kind: 'prior_mapping'; app: number; name: string; previous: string; localFile: FileState; stillObserved: boolean; remnantCandidate: boolean }
  | { kind: 'service' | 'driver'; name: string; via: 'pid'; process: number }
  | { kind: 'service' | 'driver'; name: string; via: 'configured_path'; app: number; sampledNs: string; state: string }
  | { kind: 'startup' | 'task'; name: string; via: string; app: number; sampledNs?: string; state?: string; origin?: string; scope?: string; enabled?: boolean }

export type DependencyPage = {
  sample: string
  reader?: number
  requests?: number
  sampledNs: string
  processSequence: string
  servicesSequence?: string | null
  startupSequence?: string | null
  source: string
  services: 'unavailable' | 'partial' | 'active_only' | 'complete'
  startup?: DependencyStartupCoverage | null
  partial: boolean
  total: number
  next: number | null
  rows: DependencyRow[]
}

export type DependencyTraceCommand =
  | {
      command: 'shared-dependencies'
      op: 'trace'
      sourcePid: number
      dependencyPid: number
      paths: string[]
    }
  | {
      command: 'shared-dependencies'
      op: 'trace'
      sourcePid: number
      dependencyPid: number
      paths: string[]
      servicesPid: number | null
      startupPid: number | null
    }

const validPid = (n: unknown): n is number =>
  typeof n === 'number' && Number.isInteger(n) && n >= 1 && n <= 0xffffffff

// 纯 Process+Dependency 保持原 5 键请求；启用任一共享持久化源时使用 7 键请求。
export function dependencyTraceRequest(
  sourcePid: number,
  dependencyPid: number,
  paths: string[],
  servicesPid: number | null = null,
  startupPid: number | null = null,
): DependencyTraceCommand | null {
  if (!validPid(sourcePid) || !validPid(dependencyPid) || sourcePid === dependencyPid) return null
  if (!Array.isArray(paths) || paths.length < 1 || paths.length > 8 || !paths.every(validPath)) return null
  if (new Set(paths).size !== paths.length) return null
  if (servicesPid === null && startupPid === null) {
    return { command: 'shared-dependencies', op: 'trace', sourcePid, dependencyPid, paths }
  }
  if (servicesPid !== null && !validPid(servicesPid)) return null
  if (startupPid !== null && !validPid(startupPid)) return null
  const pids = [sourcePid, dependencyPid, servicesPid, startupPid].filter((v): v is number => v !== null)
  if (new Set(pids).size !== pids.length) return null
  return { command: 'shared-dependencies', op: 'trace', sourcePid, dependencyPid, paths, servicesPid, startupPid }
}

export type DependencySharedExpected = {
  sharedServices?: boolean
  sharedStartup?: boolean
}

export function appendPage(
  previous: DependencyPage | null,
  page: DependencyPage,
  expected?: DependencySharedExpected,
): DependencyPage | null {
  if (!page?.sample || !positive(page.processSequence) || !positive(page.sampledNs) ||
      !Number.isInteger(page.total) || page.total < 1 || page.total > 512 ||
      !Array.isArray(page.rows) || !page.rows.length) return null
  const { reader, requests } = page
  if (reader !== undefined || requests !== undefined) {
    if (typeof reader !== 'number' || !Number.isInteger(reader) ||
        typeof requests !== 'number' || !Number.isInteger(requests) ||
        requests < 2 || requests > 16 || reader < 1 || reader > requests) return null
  }
  const servicesSeq = page.servicesSequence ?? null
  const startupSeq = page.startupSequence ?? null
  const startupCov = page.startup ?? null
  if (servicesSeq !== null && !positive(servicesSeq)) return null
  if (startupSeq !== null && !positive(startupSeq)) return null
  if (startupCov !== null && !(DEPENDENCY_STARTUP_COVERAGES as readonly string[]).includes(startupCov)) return null
  if (startupSeq === null && startupCov !== null && startupCov !== 'unavailable') return null
  if (expected) {
    if (expected.sharedServices !== undefined && (servicesSeq !== null) !== expected.sharedServices) return null
    if (expected.sharedStartup === true && (startupSeq === null || startupCov === null)) return null
    if (expected.sharedStartup === false && (startupSeq !== null || (startupCov !== null && startupCov !== 'unavailable'))) {
      return null
    }
  }
  for (const row of page.rows) {
    if (row && (row.kind === 'startup' || row.kind === 'task')) {
      if (startupSeq === null) return null
      if (!validPath(row.name) || !Number.isInteger(row.app) || row.app < 0 || row.app > 7) return null
      if (row.sampledNs !== undefined && !positive(row.sampledNs)) return null
    }
  }
  if (previous && (previous.reader !== reader || previous.requests !== requests || previous.next === null || previous.next !== previous.rows.length ||
      previous.sample !== page.sample || previous.processSequence !== page.processSequence ||
      (previous.servicesSequence ?? null) !== servicesSeq ||
      (previous.startupSequence ?? null) !== startupSeq ||
      (previous.startup ?? null) !== startupCov ||
      previous.sampledNs !== page.sampledNs || previous.total !== page.total ||
      previous.source !== page.source || previous.services !== page.services || previous.partial !== page.partial)) return null
  const count = (previous?.rows.length ?? 0) + page.rows.length
  if (count > page.total || page.next !== (count === page.total ? null : count)) return null
  if (!previous) return page
  previous.rows.push(...page.rows)
  previous.next = page.next
  return previous
}
