// 宿主逐页核验。只有来源、时间、序号和页位置都连续，才展示同一批次的结果。
export type FileState = 'missing' | 'present' | 'unknown' | null
export type DependencyRow =
  | { kind: 'image'; app: number; observed: number; nameCollision: boolean }
  | { kind: 'process'; id: number; app: number; pid: number; startedNs: string | null; partial: boolean }
  | { kind: 'module'; id: number; name: string; users: number[]; shared: boolean; nameCollision: boolean; runtimeHint: string | null; localFile: FileState; processes: number[] }
  | { kind: 'prior_mapping'; app: number; name: string; previous: string; localFile: FileState; stillObserved: boolean; remnantCandidate: boolean }
  | { kind: 'service' | 'driver'; name: string; via: 'pid'; process: number }
  | { kind: 'service' | 'driver'; name: string; via: 'configured_path'; app: number; sampledNs: string; state: string }

export type DependencyPage = {
  sample: string
  reader?: number
  requests?: number
  sampledNs: string
  processSequence: string
  source: string
  services: 'unavailable' | 'partial' | 'active_only' | 'complete'
  partial: boolean
  total: number
  next: number | null
  rows: DependencyRow[]
}

export function appendPage(previous: DependencyPage | null, page: DependencyPage): DependencyPage | null {
  if (!page?.sample || !/^[1-9]\d*$/.test(page.processSequence) || !/^[1-9]\d*$/.test(page.sampledNs) ||
      !Number.isInteger(page.total) || page.total < 1 || page.total > 512 ||
      !Array.isArray(page.rows) || !page.rows.length) return null
  const { reader, requests } = page
  if (reader !== undefined || requests !== undefined) {
    if (typeof reader !== 'number' || !Number.isInteger(reader) ||
        typeof requests !== 'number' || !Number.isInteger(requests) ||
        requests < 2 || requests > 16 || reader < 1 || reader > requests) return null
  }
  if (previous && (previous.reader !== reader || previous.requests !== requests || previous.next === null || previous.next !== previous.rows.length ||
      previous.sample !== page.sample || previous.processSequence !== page.processSequence ||
      previous.sampledNs !== page.sampledNs || previous.total !== page.total ||
      previous.source !== page.source || previous.services !== page.services || previous.partial !== page.partial)) return null
  const count = (previous?.rows.length ?? 0) + page.rows.length
  if (count > page.total || page.next !== (count === page.total ? null : count)) return null
  if (!previous) return page
  previous.rows.push(...page.rows)
  previous.next = page.next
  return previous
}
