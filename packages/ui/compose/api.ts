import type {
  DashboardLayout,
  HostState,
  Language,
  OnboardingState,
  PluginFilterValue,
  PluginInfo,
  ScopeState,
  TrayReleaseDelay,
  TrayReleaseState,
  TrayWebViewState,
  UiResumeState,
  UiStyle,
} from './types'

export const DEFAULT_UI_STYLE: UiStyle = {
  titlebar: '1C',
  sidebar: '2C',
  whitePreset: '3C',
  blackPreset: '4C',
  glassPreset: '5C',
  card: '6C',
  table: '7C',
  controls: '8A',
  backdrop: 'desktop',
  entrance: 'fade-in',
  hover: 'card-hover',
  switchStyle: 'ink-switch',
  confirmStyle: 'dialog',
  loader: 'level-bars',
  radiusPx: 14,
  blurPx: 18,
  opacityPct: 68,
}

export function normalizeUiStyle(raw: UiStyle | null | undefined): UiStyle {
  if (!raw) return DEFAULT_UI_STYLE
  return {
    titlebar: ['1A', '1B', '1C'].includes(raw.titlebar) ? raw.titlebar : DEFAULT_UI_STYLE.titlebar,
    sidebar: ['2A', '2B', '2C'].includes(raw.sidebar) ? raw.sidebar : DEFAULT_UI_STYLE.sidebar,
    whitePreset: ['3A', '3B', '3C'].includes(raw.whitePreset) ? raw.whitePreset : DEFAULT_UI_STYLE.whitePreset,
    blackPreset: ['4A', '4B', '4C'].includes(raw.blackPreset) ? raw.blackPreset : DEFAULT_UI_STYLE.blackPreset,
    glassPreset: ['5A', '5B', '5C'].includes(raw.glassPreset) ? raw.glassPreset : DEFAULT_UI_STYLE.glassPreset,
    card: ['6A', '6B', '6C'].includes(raw.card) ? raw.card : DEFAULT_UI_STYLE.card,
    table: ['7A', '7B', '7C'].includes(raw.table) ? raw.table : DEFAULT_UI_STYLE.table,
    controls: ['8A', '8B', '8C'].includes(raw.controls) ? raw.controls : DEFAULT_UI_STYLE.controls,
    backdrop: raw.backdrop === 'aurora' ? 'aurora' : 'desktop',
    entrance: ['fade-in', 'fade-up', 'fade-down', 'scale-in', 'slide-left', 'slide-right', 'zoom-in', 'none'].includes(raw.entrance)
      ? raw.entrance
      : DEFAULT_UI_STYLE.entrance,
    hover: ['card-hover', 'tilt-card', 'none'].includes(raw.hover) ? raw.hover : DEFAULT_UI_STYLE.hover,
    switchStyle: raw.switchStyle === 'switch' ? 'switch' : 'ink-switch',
    confirmStyle: raw.confirmStyle === 'hold-to-confirm' ? 'hold-to-confirm' : 'dialog',
    loader: raw.loader || DEFAULT_UI_STYLE.loader,
    radiusPx: Math.min(22, Math.max(8, Number(raw.radiusPx) || DEFAULT_UI_STYLE.radiusPx)),
    blurPx: Math.min(32, Math.max(6, Number(raw.blurPx) || DEFAULT_UI_STYLE.blurPx)),
    opacityPct: Math.min(88, Math.max(38, Number(raw.opacityPct) || DEFAULT_UI_STYLE.opacityPct)),
  }
}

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
  startup: null,
  theme: null,
  language: null,
  systemLocale: null,
  close: null,
  closePending: false,
  trayRelease: null,
  uiResume: null,
  dashboard: null,
  uiStyle: null,
  nativeChrome: false,
  supportedMonitors: [],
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
    trayRelease: parseTrayReleaseState(next.trayRelease),
    uiResume: parseUiResumeState(next.uiResume),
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

let pendingDecisions = 0

export function canReleaseHiddenPage() {
  return pendingDecisions === 0 &&
    !document.querySelector('dialog[open], [role="dialog"], [role="alertdialog"], [aria-modal="true"], [data-tray-hold="true"], [aria-busy="true"]')
}

export async function postCommand<T = Record<string, unknown>>(
  body: Record<string, unknown>,
  signal?: AbortSignal,
): Promise<{ ok: boolean; error: string | null; data: T }> {
  const track = typeof body.command === 'string' && ![
    'tray-hide', 'tray-ready', 'set-close', 'window-close-click', 'set-ui-resume',
    'pulse-live', 'pulse-buffer-status', 'sampler-status', 'self-usage',
  ].includes(body.command)
  if (track) pendingDecisions++
  try {
    return await submitCommand<T>(body, signal)
  } finally {
    if (track) pendingDecisions--
  }
}

async function submitCommand<T>(
  body: Record<string, unknown>,
  signal?: AbortSignal,
): Promise<{ ok: boolean; error: string | null; data: T }> {
  const response = await fetch('/command', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
    signal,
  }).catch(() => null)
  if (!response) return { ok: false, error: 'host_unavailable', data: {} as T }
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

// 先验证文本，避免无效数字序列化为 null，意外变成无限期保留。
export function wholeNumber(text: string, min: number, max: number): number | undefined {
  const value = text.trim()
  if (!/^\d+$/.test(value)) return undefined
  const number = Number(value)
  return Number.isSafeInteger(number) && number >= min && number <= max ? number : undefined
}

export function retentionDays(text: string) {
  return text.trim() === '' ? null : wholeNumber(text, 1, 0xffffffff)
}

// The host advertises its adapters. Existing grants and pending permissions stay authoritative.
export function pluginChecked(state: HostState, plugin: PluginInfo) {
  if (plugin.id === 'strata.rescue') return false
  return state.supportedMonitors.includes(plugin.id)
    ? plugin.enabled === true
    : state.onboarding.optedIn.includes(plugin.id)
}

export function isSampler(id: string) {
  return id === 'strata.process' || id === 'strata.services' || id === 'strata.startup'
}

export type ScopePrerequisite = 'roots' | 'interfaces' | 'process'

export function pluginScopeMissing(state: HostState, pluginId: string): ScopePrerequisite[] {
  const scope = state.onboarding.scope
  const missing: ScopePrerequisite[] = []
  if (!scope.roots?.length) missing.push('roots')
  if (pluginId === 'strata.net' && !scope.interfaces?.length) missing.push('interfaces')
  if (
    (pluginId === 'strata.process' || pluginId === 'strata.apps' || pluginId === 'strata.dependency') &&
    !scope.watchProcesses &&
    !scope.processes?.length
  ) {
    missing.push('process')
  }
  return missing
}

export function pluginToggle(state: HostState, plugin: PluginInfo) {
  if (plugin.id === 'strata.rescue') return 'unavailable'
  if (pluginChecked(state, plugin)) {
    return 'disable'
  }
  if (plugin.pending.length) return 'pending'
  if (!state.supportedMonitors.includes(plugin.id)) return 'unavailable'
  if (pluginScopeMissing(state, plugin.id).length > 0) return 'scope'
  return 'enable'
}

export function quickSteps(folder: string) {
  return [
    { command: 'opt-in', ids: ['strata.pulse', 'strata.health', 'strata.budget'] },
    { command: 'set-scope', roots: [folder], fileTypes: [], processes: [], software: [], registry: [], interfaces: [], watchProcesses: false },
    ...['retention', 'boot', 'encryption', 'mcp', 'baseline'].map(step => ({ command: 'skip-onboarding', step })),
    { command: 'start-live' },
  ]
}

export function implemented(plugin: PluginInfo) {
  return ['ready', 'faulted', 'unavailable'].includes(plugin.availability)
}

export function runningPhase(plugin: PluginInfo | undefined) {
  return plugin?.enabled && (plugin.phase === 'running' || plugin.phase === 'paused')
    ? plugin.phase
    : null
}

export function linesFromText(value: string): string[] {
  return value
    .split(/\r?\n/)
    .map((item) => item.trim())
    .filter(Boolean)
}

export function formatBytes(bytes: number | undefined | null): string {
  if (bytes === undefined || bytes === null || !Number.isFinite(bytes)) return '—'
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

export const TRAY_RELEASE_DELAYS = ['immediate', 60, 300, 900, 1800, 0] as const

export const TRAY_WEBVIEW_STATES = [
  'attached',
  'hidden_paused',
  'releasing',
  'released',
  'unavailable',
  'unsupported',
] as const

export const PLUGIN_FILTER_VALUES = ['all', 'implemented', 'planned', 'opted_in'] as const

export const OFFICIAL_ROUTES = [
  '/',
  '/analytics',
  '/history',
  '/history/pulse',
  '/plugins',
  '/activity',
  '/activity/shared',
  '/activity/dependencies',
  '/activity/security',
  '/telemetry',
  '/network',
  '/disks',
  '/service',
  '/self-usage',
  '/settings',
  '/settings/capture-policy',
  '/scripts',
  '/filters',
  '/tags',
  '/storage',
] as const

const U64_MAX = 18446744073709551615n
const TRAY_RELEASE_KEYS = new Set([
  'delaySecs',
  'configured',
  'supported',
  'webviewState',
  'releaseCount',
  'lastReleasedUnixMs',
])
const UI_RESUME_KEYS = new Set(['route', 'sidebarCollapsed', 'pluginFilter'])

function isPlainRecord(raw: unknown): raw is Record<string, unknown> {
  return typeof raw === 'object' && raw !== null && !Array.isArray(raw)
}

export function isTrayReleaseDelay(value: unknown): value is TrayReleaseDelay {
  return TRAY_RELEASE_DELAYS.some((delay) => delay === value)
}

export function isTrayWebViewState(value: unknown): value is TrayWebViewState {
  return typeof value === 'string' && (TRAY_WEBVIEW_STATES as readonly string[]).includes(value)
}

export function isPluginFilterValue(value: unknown): value is PluginFilterValue {
  return typeof value === 'string' && (PLUGIN_FILTER_VALUES as readonly string[]).includes(value)
}

export function isOfficialRoute(value: unknown): value is (typeof OFFICIAL_ROUTES)[number] {
  return typeof value === 'string' && (OFFICIAL_ROUTES as readonly string[]).includes(value)
}

export function parseDecimalU64(raw: unknown): string | null {
  if (typeof raw !== 'string' || !/^(?:0|[1-9]\d{0,19})$/.test(raw)) return null
  return BigInt(raw) <= U64_MAX ? raw : null
}

export function parseTrayReleaseState(raw: unknown): TrayReleaseState | null {
  if (!isPlainRecord(raw)) return null
  const keys = Object.keys(raw)
  if (keys.length !== TRAY_RELEASE_KEYS.size || !keys.every((key) => TRAY_RELEASE_KEYS.has(key))) {
    return null
  }
  const { delaySecs, configured, supported, webviewState, releaseCount, lastReleasedUnixMs } = raw
  if (!isTrayReleaseDelay(delaySecs)) return null
  if (typeof configured !== 'boolean' || typeof supported !== 'boolean') return null
  if (!isTrayWebViewState(webviewState)) return null
  if (supported !== (webviewState !== 'unsupported')) return null
  if (typeof releaseCount !== 'number' || !Number.isSafeInteger(releaseCount) || releaseCount < 0) {
    return null
  }
  let parsedLastReleased: string | null = null
  if (lastReleasedUnixMs !== null) {
    parsedLastReleased = parseDecimalU64(lastReleasedUnixMs)
    if (parsedLastReleased === null) return null
  }
  return {
    delaySecs,
    configured,
    supported,
    webviewState,
    releaseCount,
    lastReleasedUnixMs: parsedLastReleased,
  }
}

export function parseUiResumeState(raw: unknown): UiResumeState | null {
  if (!isPlainRecord(raw)) return null
  const keys = Object.keys(raw)
  if (keys.length < 2 || keys.length > 3 || !keys.every((key) => UI_RESUME_KEYS.has(key))) {
    return null
  }
  const { route, sidebarCollapsed, pluginFilter } = raw
  if (!isOfficialRoute(route) || typeof sidebarCollapsed !== 'boolean') return null
  if ('pluginFilter' in raw && pluginFilter !== undefined) {
    if (!isPluginFilterValue(pluginFilter)) return null
    return { route, sidebarCollapsed, pluginFilter }
  }
  return { route, sidebarCollapsed }
}

export function trayReleaseRequest(delaySecs: unknown): { command: 'set-tray-release'; delaySecs: TrayReleaseDelay } | null {
  if (!isTrayReleaseDelay(delaySecs)) return null
  return { command: 'set-tray-release', delaySecs }
}

export async function setTrayRelease(delaySecs: TrayReleaseDelay, signal?: AbortSignal) {
  const payload = trayReleaseRequest(delaySecs)
  if (!payload) return { ok: false, error: 'invalid_record', data: {} as Record<string, unknown> }
  return postCommand(payload, signal)
}

export function uiResumeRequest(
  payload: unknown,
):
  | {
      command: 'set-ui-resume'
      route: string
      sidebarCollapsed: boolean
      pluginFilter?: PluginFilterValue
    }
  | null {
  const valid = parseUiResumeState(payload)
  if (!valid) return null
  if (valid.pluginFilter !== undefined) {
    return {
      command: 'set-ui-resume',
      route: valid.route,
      sidebarCollapsed: valid.sidebarCollapsed,
      pluginFilter: valid.pluginFilter,
    }
  }
  return {
    command: 'set-ui-resume',
    route: valid.route,
    sidebarCollapsed: valid.sidebarCollapsed,
  }
}

export async function setUiResume(payload: UiResumeState, signal?: AbortSignal) {
  const body = uiResumeRequest(payload)
  if (!body) return { ok: false, error: 'invalid_record', data: {} as Record<string, unknown> }
  return postCommand(body, signal)
}

export function canResumeUiState(state: HostState): boolean {
  return (
    state.run !== 'not_observed' &&
    state.storage === 'ready' &&
    state.onboarding.complete === true &&
    state.protection !== null &&
    state.protection.locked === false
  )
}

export function resolveAuthorizedUiResume(state: HostState): UiResumeState | null {
  if (!canResumeUiState(state)) return null
  return parseUiResumeState(state.uiResume)
}

export function formatUnixMs(unixMs: string | null | undefined, lang: Language): string | null {
  const valid = parseDecimalU64(unixMs)
  if (valid === null) return null
  const ms = Number(valid)
  if (!Number.isSafeInteger(ms)) return valid
  const date = new Date(ms)
  if (Number.isNaN(date.getTime())) return valid
  return date.toLocaleString(lang === 'zh-CN' ? 'zh-CN' : 'en-GB', { hour12: false })
}
