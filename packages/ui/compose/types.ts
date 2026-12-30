export type Language = 'en' | 'zh-CN'
export type ThemeName = 'white-acrylic' | 'black-acrylic' | 'liquid-glass'
export type CloseName = 'ask' | 'tray' | 'exit'
export type TrayReleaseDelay = 'immediate' | 0 | 60 | 300 | 900 | 1800
export type TrayWebViewState =
  | 'attached'
  | 'hidden_paused'
  | 'releasing'
  | 'released'
  | 'unavailable'
  | 'unsupported'
export type PluginFilterValue = 'all' | 'implemented' | 'planned' | 'opted_in'

export type TrayReleaseState = {
  delaySecs: TrayReleaseDelay
  configured: boolean
  supported: boolean
  webviewState: TrayWebViewState
  releaseCount: number
  lastReleasedUnixMs: string | null
}

export type UiResumeState = {
  route: string
  sidebarCollapsed: boolean
  pluginFilter?: PluginFilterValue
}

export type ScopeState = {
  roots: string[]
  fileTypes: string[]
  processes: string[]
  software: string[]
  registry: string[]
  interfaces: string[]
  watchProcesses: boolean
}

export type OnboardingState = {
  step: string
  complete: boolean
  skipped: string[]
  language: string | null
  optedIn: string[]
  rescue: boolean
  mcp: boolean
  encryption: boolean
  baseline: string | null
  baselineLabel: string | null
  retentionDays: number | null
  scripts: boolean
  automaticSnapshots: boolean
  scope: ScopeState
}

export type MarkerState = {
  sequence: number
  activity: string
  reason: string
  releaseDrivers: boolean
}

export type PluginInfo = {
  id: string
  name: string
  plan: number
  kind: string
  phase: string
  availability: string
  enabled: boolean
  grants: string[]
  pending: string[]
  pid: number | null
}

export type DashboardLayout = {
  widgets: string[]
  hidden: string[]
  density: 'comfortable' | 'compact'
  refreshMs: 0 | 1000 | 2000 | 5000 | 10000
}

export type ProtectionState = {
  encrypted: boolean
  locked: boolean
  autoLockSecs: number
}

export type StorageRung = {
  usage?: number
  first?: number
  repeat?: number
  declines?: number
  armed?: number
  pending?: boolean
  crossed?: number
  next?: number
}

export type StorageResult = {
  enabled?: boolean
  storage?: string
  proposal?: string | null
  pending?: boolean
  deleted?: boolean
  code?: string
  id?: string
  capture?: StorageRung
  logs?: StorageRung
  deletable?: unknown[]
  held?: unknown[]
}

export type UiStyle = {
  titlebar: '1A' | '1B' | '1C'
  sidebar: '2A' | '2B' | '2C'
  whitePreset: '3A' | '3B' | '3C'
  blackPreset: '4A' | '4B' | '4C'
  glassPreset: '5A' | '5B' | '5C'
  card: '6A' | '6B' | '6C'
  table: '7A' | '7B' | '7C'
  controls: '8A' | '8B' | '8C'
  backdrop: 'desktop' | 'aurora'
  entrance: 'fade-in' | 'fade-up' | 'fade-down' | 'scale-in' | 'slide-left' | 'slide-right' | 'zoom-in' | 'none'
  hover: 'card-hover' | 'tilt-card' | 'none'
  switchStyle: 'ink-switch' | 'switch'
  confirmStyle: 'dialog' | 'hold-to-confirm'
  loader: string
  radiusPx: number
  blurPx: number
  opacityPct: number
}

export type StartupSample = {
  startedUnixMs: number | null
  elapsedUs: number | null
  treeProcesses: number | null
  treeGaps: number | null
  treeRssKiB: number | null
  treeCpuUs: number | null
  treeReadBytes: number | null
  treeWriteBytes: number | null
  serviceRssKiB: number | null
  serviceCpuUs: number | null
  cpuUs: number | null
  rssKiB: number | null
  peakRssKiB: number | null
  readBytes: number | null
  writeBytes: number | null
  status: 'pending' | 'saved' | 'failed'
}

export type CompressionStats = {
  algorithm: string
  level: number
  raw_bytes: number
  stored_bytes: number
  saved_bytes: number
  compressed_records: number
  raw_records: number
  saved_percent: number
}

export type HostState = {
  supportedMonitors: string[]
  startup: StartupSample | null
  compression?: CompressionStats | null
  theme: ThemeName | null
  language: Language | null
  systemLocale: string | null
  close: CloseName | null
  closePending: boolean
  trayRelease?: TrayReleaseState | null
  uiResume?: UiResumeState | null
  dashboard: DashboardLayout | null
  uiStyle: UiStyle | null
  nativeChrome: boolean
  user: string
  storage: string
  selectedRoot: string | null
  protection: ProtectionState | null
  storageSummary: StorageResult | null
  run: string
  service: string
  plugins: PluginInfo[]
  privilege: string
  paused: boolean
  collectors: string
  drivers: string
  onboarding: OnboardingState
  markers: MarkerState[]
  markersNote: string | null
  settings: { startAtLogin: boolean; monitoredRoots: string[] }
}

export type FilterResult = {
  enabled?: boolean
  ok?: boolean
  phase?: string
  kept?: number
  avoided?: number
  overhead?: number
  suppressed?: number
  code?: string
}

export type TagResult = {
  enabled?: boolean
  ok?: boolean
  code?: string
  safety?: string
  actor?: string
  wrote?: boolean
}

export type ScriptResult = {
  toolsReady?: boolean
  error?: string
  scriptEnabled?: boolean
  output?: string
  state?: string
  line?: number
  enabled?: boolean
  presets?: number
  ok?: boolean
  code?: string
  id?: string
  pending?: boolean
  tokens?: unknown
  items?: unknown
}

export type PluginQueryResult = {
  enabled?: boolean
  ok?: boolean
  status?: string
  code?: string
  raw?: string
  fields?: Record<string, string>
  [key: string]: unknown
}
