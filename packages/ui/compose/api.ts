import type { DashboardLayout, HostState, OnboardingState, ScopeState } from './types'

export const DEFAULT_DASHBOARD_WIDGETS = [
  'workspace',
  'modes',
  'plugins-summary',
  'storage-guard',
  'service-telemetry',
] as const

export const DEFAULT_DASHBOARD: DashboardLayout = {
  widgets: [...DEFAULT_DASHBOARD_WIDGETS],
  hidden: [],
  density: 'comfortable',
  refreshMs: 2000,
}

export const emptyScope: ScopeState = {
  roots: [],
  fileTypes: [],
  processes: [],
  software: [],
  registry: [],
  interfaces: [],
  watchProcesses: false,
}

export const emptyOnboarding: OnboardingState = {
  step: 'language',
  complete: false,
  skipped: [],
  language: null,
  optedIn: [],
  rescue: false,
  mcp: false,
  encryption: false,
  baseline: null,
  baselineLabel: null,
  retentionDays: null,
  scripts: false,
  automaticSnapshots: false,
  scope: emptyScope,
}

export const emptyState: HostState = {
  theme: null,
  language: null,
  systemLocale: null,
  close: null,
  closePending: false,
  dashboard: null,
  user: '',
  storage: '',
  selectedRoot: null,
  protection: null,
  storageSummary: null,
  run: '',
  service: '',
  plugins: [],
  privilege: '',
  paused: false,
  collectors: '',
  drivers: '',
  onboarding: emptyOnboarding,
  markers: [],
  markersNote: null,
  settings: { startAtLogin: false, monitoredRoots: [] },
}

export async function fetchHostState(): Promise<HostState | null> {
  const response = await fetch('/state')
  if (!response.ok) return null
  const next = (await response.json()) as HostState
  return {
    ...emptyState,
    ...next,
    onboarding: {
      ...emptyOnboarding,
      ...next.onboarding,
      scope: { ...emptyScope, ...next.onboarding?.scope },
    },
    settings: { ...emptyState.settings, ...next.settings },
    markers: next.markers ?? [],
    plugins: next.plugins ?? [],
  }
}

export async function postCommand<T = Record<string, unknown>>(
  body: Record<string, unknown>,
): Promise<{ ok: boolean; error: string | null; data: T }> {
  const response = await fetch('/command', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  })
  const data = (await response.json().catch(() => ({}))) as T & { error?: string }
  if (!response.ok) {
    return {
      ok: false,
      error: typeof data?.error === 'string' ? data.error : String(response.status),
      data,
    }
  }
  return { ok: true, error: null, data }
}

export function normalizeDashboard(raw: DashboardLayout | null): DashboardLayout {
  if (!raw) return DEFAULT_DASHBOARD
  const validIds = new Set<string>(DEFAULT_DASHBOARD_WIDGETS)
  const ordered = raw.widgets.filter((id) => validIds.has(id))
  for (const id of DEFAULT_DASHBOARD_WIDGETS) {
    if (!ordered.includes(id)) ordered.push(id)
  }
  return {
    widgets: ordered,
    hidden: raw.hidden.filter((id) => validIds.has(id)),
    density: raw.density === 'compact' ? 'compact' : 'comfortable',
    refreshMs: [0, 1000, 2000, 5000, 10000].includes(raw.refreshMs) ? raw.refreshMs : 2000,
  }
}

export function linesFromText(value: string): string[] {
  return value
    .split(/\r?\n/)
    .map((item) => item.trim())
    .filter(Boolean)
}

export function formatBytes(bytes: number | undefined | null): string {
  if (bytes === undefined || bytes === null || Number.isNaN(bytes)) return '0 B'
  if (bytes < 1024) return `${bytes} B`
  const units = ['KiB', 'MiB', 'GiB', 'TiB']
  let value = bytes / 1024
  let index = 0
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024
    index += 1
  }
  return `${value.toFixed(value >= 10 ? 1 : 2)} ${units[index]}`
}

export function downloadExport(filename: string, content: string, mime: string) {
  const blob = new Blob([content], { type: mime })
  const url = URL.createObjectURL(blob)
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = filename
  document.body.appendChild(anchor)
  anchor.click()
  anchor.remove()
  URL.revokeObjectURL(url)
}

export function toCsv(headers: string[], rows: (string | number | boolean | null | undefined)[][]): string {
  const escape = (cell: string | number | boolean | null | undefined) => {
    const text = cell === null || cell === undefined ? '' : String(cell)
    return /[",\r\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text
  }
  return [headers.map(escape).join(','), ...rows.map((row) => row.map(escape).join(','))].join('\n')
}
