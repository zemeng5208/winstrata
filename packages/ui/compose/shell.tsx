import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react'
import { Outlet, Link, useNavigate, useRouterState } from '@tanstack/react-router'
import {
  Activity,
  ArrowDown,
  ArrowUp,
  Blocks,
  Cpu,
  Download,
  Eye,
  EyeOff,
  Filter,
  HardDrive,
  History,
  Languages,
  LayoutDashboard,
  Lock,
  Minus,
  Network,
  Palette,
  PanelLeft,
  PieChart,
  RefreshCw,
  RotateCcw,
  Search,
  Server,
  Settings,
  ShieldAlert,
  SlidersHorizontal,
  Square,
  SquareTerminal,
  Tags,
  Unlock,
  X,
} from 'lucide-react'
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip as ChartTooltip, XAxis, YAxis } from 'recharts'
import { FadeIn } from '../vendor/amicro/fade-in'
import { FadeUp } from '../vendor/amicro/fade-up'
import { liquidGlass } from '../vendor/glasswork/lens.js'
import { AppTitle } from '../vendor/shadcn-admin/src/components/layout/app-title'
import { AuthenticatedLayout } from '../vendor/shadcn-admin/src/components/layout/authenticated-layout'
import { Header } from '../vendor/shadcn-admin/src/components/layout/header'
import { Main } from '../vendor/shadcn-admin/src/components/layout/main'
import { NavGroup } from '../vendor/shadcn-admin/src/components/layout/nav-group'
import { Alert, AlertDescription, AlertTitle } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Avatar, AvatarFallback } from '../vendor/shadcn-admin/src/components/ui/avatar'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import { Checkbox } from '../vendor/shadcn-admin/src/components/ui/checkbox'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../vendor/shadcn-admin/src/components/ui/dialog'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '../vendor/shadcn-admin/src/components/ui/dropdown-menu'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { Label } from '../vendor/shadcn-admin/src/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '../vendor/shadcn-admin/src/components/ui/select'
import { Separator } from '../vendor/shadcn-admin/src/components/ui/separator'
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarRail,
} from '../vendor/shadcn-admin/src/components/ui/sidebar'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '../vendor/shadcn-admin/src/components/ui/tabs'
import { Textarea } from '../vendor/shadcn-admin/src/components/ui/textarea'
import { useLayout } from '../vendor/shadcn-admin/src/context/layout-provider'
import {
  DEFAULT_DASHBOARD,
  DEFAULT_DASHBOARD_WIDGETS,
  DEFAULT_UI_STYLE,
  TRAY_RELEASE_DELAYS,
  canReleaseHiddenPage,
  canResumeUiState,
  downloadExport,
  emptyState,
  fetchHostState,
  formatBytes,
  formatUnixMs,
  implemented,
  isOfficialRoute,
  isSampler,
  pluginChecked,
  pluginScopeMissing,
  pluginToggle,
  quickSteps,
  linesFromText,
  normalizeDashboard,
  normalizeUiStyle,
  postCommand,
  resolveAuthorizedUiResume,
  retentionDays,
  runningPhase,
  setTrayRelease,
  setUiResume,
  wholeNumber,
} from './api'
import { OverviewBentoCockpit } from './bento-widgets'
import type { CpuTrend } from './pulse-series'
import { copyFor, resolveLanguage, trayReleaseCopyFor, type Copy, type Language } from './copy'
import { ALL_MOMENTS_LOADERS, InkSwitch, MomentsLoader, SignalReturn } from './moments'
import { HoverCardFrame, MotionEntrance, SmartLoader, SmartSwitch } from './slots'
import type {
  DashboardLayout,
  HostState,
  PluginFilterValue,
  PluginInfo,
  ScopeState,
  ThemeName,
  TrayReleaseDelay,
  UiStyle,
} from './types'

export type { ThemeName } from './types'

type PulseView = { trend?: CpuTrend }

const HostContext = createContext<{
  state: HostState
  refresh: () => Promise<void>
  pulseView: PulseView
  pluginFilter: PluginFilterValue
  setPluginFilter: (next: PluginFilterValue) => void
}>({
  state: emptyState,
  pulseView: {},
  refresh: async () => undefined,
  pluginFilter: 'all',
  setPluginFilter: () => undefined,
})

export function useHost() {
  return useContext(HostContext).state
}

export function providerStep(
  state: HostState,
  providers: (PluginInfo | undefined)[],
  enable: string,
  missingScope?: string,
): [string, string, string] | null {
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const { complete, optedIn } = state.onboarding
  const ready = providers.every((p) => p && p.enabled && !p.pending.length && optedIn.includes(p.id))
  const live = state.run === 'live' && !state.paused
  const locked = !state.protection || state.protection.locked
  const paused = providers.some((p) => runningPhase(p) === 'paused')
  const running = providers.every((p) => runningPhase(p) === 'running' && p?.pid)

  let step: [string, string, string] | null = null
  if (locked) {
    step = ['/settings', copy.settings, copy.unlockFirst]
  } else if (!complete) {
    step = ['/', copy.overview, zh ? '请先在概览中完成初始设置。' : 'Finish setup in Overview first.']
  } else if (missingScope) {
    step = ['/settings', copy.settings, missingScope]
  } else if (!ready) {
    step = ['/plugins', copy.plugins, enable]
  } else if (!live) {
    step = ['/service', copy.service, zh ? '请启动或恢复实时监控。' : 'Start or resume live monitoring.']
  } else if (!state.plugins.some((p) => p.pid)) {
    step = ['/service', copy.service, zh
      ? `监控已开启，采集器尚未连接。请在“${copy.service}”中依次选择“${copy.pause}”和“${copy.resume}”，重新连接已启用的插件。`
      : `Monitoring is on. To reconnect enabled plugins, go to ${copy.service} and select ${copy.pause}, then ${copy.resume}.`]
  } else if (paused || !running) {
    step = ['/plugins', copy.plugins, paused
      ? (zh ? '采集已暂停。在插件中心恢复采集后再查看。' : 'Collection is paused. Resume it in Plugins.')
      : (zh ? '采集器已停止。请在插件中心关闭已停止的插件，再重新启用。' : 'In Plugins, turn the stopped plugin off and back on.')]
  }
  return step
}

export function usePulseView() {
  return useContext(HostContext).pulseView
}

export function useRefreshState() {
  return useContext(HostContext).refresh
}

// 在页面隐藏或卸载时取消敏感请求。切换路由后不得继续展示旧结果。
export function usePrivateView(reset: () => void, cancel: () => void) {
  useEffect(() => {
    const hide = () => { if (document.hidden) reset() }
    document.addEventListener('visibilitychange', hide)
    window.addEventListener('pagehide', reset)
    return () => {
      cancel()
      document.removeEventListener('visibilitychange', hide)
      window.removeEventListener('pagehide', reset)
    }
  }, [cancel, reset])
}

function effectiveTheme(theme: ThemeName | null): ThemeName {
  return theme ?? 'white-acrylic'
}

function commandMessage(error: string | null, copy: Copy) {
  switch (error) {
    case 'host_unavailable': return copy.stateFailed
    case 'sampler_unavailable': return copy.samplerRetry
    case 'not_found':
    case 'expected a local drive path':
    case 'expected an absolute path without parent traversal': return copy.invalidPath
    case 'select at least one monitoring scope': return copy.missingScope
    case 'file type is not a short extension': return copy.invalidExtension
    case 'password must be 8 to 1024 bytes': return copy.invalidPassword
    case 'password is not valid': return copy.wrongPassword
    case 'storage is locked': return copy.unlockFirst
    case 'enable encryption before the first stored record': return copy.firstRecord
    default: return error
  }
}

function useCommandRunner() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const refresh = useRefreshState()
  const [notice, setNotice] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  const run = useCallback(
    async (body: Record<string, unknown>) => {
      setBusy(true)
      try {
        const result = await postCommand(body)
        setNotice(
          result.data?.code === 'control_busy'
            ? copy.pluginFileBusy
            : commandMessage(result.error, copy),
        )
        await refresh()
        return result
      } finally {
        setBusy(false)
      }
    },
    [refresh, copy],
  )

  return { notice, setNotice, busy, run }
}

function isDarkAppearance(theme: ThemeName | null, uiStyle?: UiStyle): boolean {
  const active = effectiveTheme(theme)
  if (active === 'black-acrylic') return true
  return active === 'liquid-glass' && uiStyle?.glassPreset === '5B'
}

function glassSurface(theme: ThemeName | null, uiStyle?: UiStyle) {
  return {
    className: 'glass ws-shell-glass',
    kind: isDarkAppearance(theme, uiStyle) ? 'dark' : 'light',
  }
}

export function cardSurface(theme: ThemeName | null, uiStyle?: UiStyle) {
  return {
    className: 'glass ws-card-glass',
    kind: isDarkAppearance(theme, uiStyle) ? 'dark' : 'light',
  }
}

function pluginRoute(id: string): string | null {
  switch (id) {
    case 'strata.filter':
      return '/filters'
    case 'strata.tag':
      return '/tags'
    case 'strata.script':
      return '/scripts'
    case 'strata.storage':
      return '/storage'
    case 'strata.net':
      return '/network'
    case 'strata.disk':
      return '/disks'
    case 'strata.pulse':
    case 'strata.health':
    case 'strata.budget':
      return '/telemetry'
    case 'strata.apps':
      return '/activity/shared'
    case 'strata.dependency':
      return '/activity/dependencies'
    case 'strata.security':
      return '/activity/security'
    case 'strata.process':
    case 'strata.services':
    case 'strata.startup':
    case 'strata.trace':
    case 'strata.registry':
    case 'strata.env':
      return '/activity'
    default:
      return null
  }
}

function friendlyUserName(raw: string, zh: boolean): string {
  if (!raw) return zh ? '本机用户' : 'Local User'
  if (/^S-1-5-/.test(raw)) return zh ? '本机用户' : 'Local User'
  return raw
}

function OfficialSidebar({
  copy,
  activeLang,
  user,
  theme,
  uiStyle,
  runState,
  paused,
  busy = false,
  vaultLabel,
  pathname,
}: {
  copy: Copy
  activeLang: Language
  user: string
  theme: ThemeName | null
  uiStyle: UiStyle
  runState: string
  paused: boolean
  busy?: boolean
  vaultLabel: string
  pathname: string
}) {
  const glass = glassSurface(theme, uiStyle)
  const dark = isDarkAppearance(theme, uiStyle)
  const isZh = activeLang === 'zh-CN'
  const displayName = friendlyUserName(user, isZh)
  const initials = displayName.slice(0, 1).toUpperCase() || 'W'
  const StateIcon = runState === 'history' ? History : runState !== 'live' ? Server : paused ? Square : Activity
  const liveChipText =
    runState === 'live'
      ? paused
        ? copy.paused
        : isZh
          ? '实时采集'
          : 'Live collecting'
      : runState === 'history'
        ? copy.history
        : isZh
          ? '待机中 · 点击启停'
          : 'Standby · Service'

  const groups = [
    {
      title: isZh ? '核心视图' : 'Core Views',
      items: [
        { to: '/', label: isZh ? '总览仪表盘' : 'Overview', icon: LayoutDashboard },
        { to: '/analytics', label: isZh ? '统计分析仪表盘' : 'Analytics', icon: PieChart },
        { to: '/history', label: isZh ? '历史检索' : 'Saved history', icon: History },
        { to: '/plugins', label: isZh ? '插件市场 (方块视图)' : 'Plugins Market', icon: Blocks },
      ],
    },
    {
      title: isZh ? '采集与观测' : 'Telemetry & Observation',
      items: [
        { to: '/activity', label: isZh ? '实时进程与活动' : 'Processes & Activity', icon: Cpu },
        { to: '/network', label: isZh ? '网络拓扑与连接' : 'Network Topology', icon: Network },
        { to: '/disks', label: isZh ? '磁盘与文件 I/O' : 'Disks & File I/O', icon: HardDrive },
        { to: '/telemetry', label: isZh ? '遥测与健康预算' : 'Telemetry & Budget', icon: Activity },
      ],
    },
    {
      title: isZh ? '治理与安全' : 'Governance & Tools',
      items: [
        { to: '/filters', label: isZh ? '过滤规则 (白/黑栏)' : 'Filter Rules', icon: Filter },
        { to: '/tags', label: isZh ? '对象标签系统' : 'Object Tags', icon: Tags },
        { to: '/scripts', label: isZh ? '脚本中心 (VSCode)' : 'Script Workbench', icon: SquareTerminal },
        { to: '/storage', label: isZh ? '存储与长按删除' : 'Storage & Cleanup', icon: SlidersHorizontal },
      ],
    },
    {
      title: isZh ? '系统与状态' : 'System & Settings',
      items: [
        { to: '/service', label: isZh ? '服务模式与驱动' : 'Service & Modes', icon: Server },
        { to: '/settings', label: isZh ? '设置与保险库' : 'Settings & Vault', icon: Settings },
      ],
    },
  ]

  return (
    <aside className={`ws-sidebar ${glass.className}`} data-kind={glass.kind} aria-label={copy.product}>
      <div className='ws-sb-brand'>
        <div className='ws-brand-badge' aria-hidden='true'>WS</div>
        <div className='ws-sb-text min-w-0'>
          <div className='ws-brand-name truncate'>{copy.product}</div>
          <div className='ws-brand-sub truncate'>{isZh ? '官方控制台 · Win11 x64' : 'Official Host · Win11 x64'}</div>
        </div>
      </div>

      <nav className='ws-sb-nav'>
        {groups.map((group) => (
          <div key={group.title} className='flex flex-col gap-0.5'>
            <div className='ws-sb-gtitle'>{group.title}</div>
            {group.items.map((item) => {
              const Icon = item.icon
              const isActive = item.to === '/' ? pathname === '/' : pathname.startsWith(item.to)
              return (
                <Link
                  key={item.to}
                  to={item.to}
                  className={`ws-nav-btn${isActive ? ' active' : ''}`}
                  title={item.label}
                >
                  <Icon className='ws-nav-icon' />
                  <span className='ws-sb-text truncate'>{item.label}</span>
                </Link>
              )
            })}
          </div>
        ))}
      </nav>

      <div className='ws-sb-footer'>
        <Link to='/service' className='ws-loader-chip' title={liveChipText}>
          {busy ? (
            <SmartLoader loaderKey={uiStyle.loader} dark={dark} size={18} label={liveChipText} />
          ) : (
            <StateIcon className='ws-nav-icon' aria-hidden='true' />
          )}
          <span className='ws-sb-text truncate'>{liveChipText}</span>
        </Link>
        <Link to='/settings' className='ws-user-row' title={user || displayName}>
          <div className='ws-user-avatar'>{initials}</div>
          <div className='ws-sb-text min-w-0'>
            <div className='ws-user-name truncate'>{displayName}</div>
            <div className='ws-user-sub truncate'>{vaultLabel}</div>
          </div>
        </Link>
      </div>
    </aside>
  )
}

function CommandDialog({
  open,
  onOpenChange,
  copy,
  activeLang,
  onSwitchLanguage,
  onSwitchTheme,
}: {
  open: boolean
  onOpenChange: (next: boolean) => void
  copy: Copy
  activeLang: Language
  onSwitchLanguage: (lang: Language) => void
  onSwitchTheme: (theme: ThemeName) => void
}) {
  const [query, setQuery] = useState('')
  const navigate = useNavigate()

    const routes = useMemo(
    () => [
      { to: '/', label: copy.overview },
      { to: '/analytics', label: activeLang === 'zh-CN' ? '统计分析仪表盘' : 'Analytics Dashboard' },
      { to: '/history', label: activeLang === 'zh-CN' ? '历史检索' : 'Saved history' },
      { to: '/plugins', label: copy.plugins },
      { to: '/activity', label: copy.activityNav },
      { to: '/telemetry', label: copy.telemetryNav },
      { to: '/network', label: copy.networkNav },
      { to: '/disks', label: copy.disksNav },
      { to: '/filters', label: copy.filters },
      { to: '/tags', label: copy.tags },
      { to: '/scripts', label: copy.scripts },
      { to: '/storage', label: copy.storageNav },
      { to: '/service', label: copy.service },
      { to: '/settings', label: copy.settings },
      { to: '/settings/capture-policy', label: copy.capturePolicyNav },
      { to: '/self-usage', label: copy.selfUsage },
    ],
    [copy],
  )

  const q = query.trim().toLowerCase()
  const matchedRoutes = routes.filter(
    (item) => !q || item.label.toLowerCase().includes(q) || item.to.toLowerCase().includes(q),
  )

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{copy.commandTitle}</DialogTitle>
          <DialogDescription>{copy.commandPlaceholder}</DialogDescription>
        </DialogHeader>
        <Input
          autoFocus
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={copy.commandPlaceholder}
        />
        <div className='flex flex-col gap-2 max-h-72 overflow-y-auto'>
          <div className='text-xs font-medium text-muted-foreground'>{copy.quickNavigate}</div>
          {matchedRoutes.length === 0 ? (
            <p className='text-sm text-muted-foreground'>{copy.commandEmpty}</p>
          ) : (
            <div className='grid grid-cols-1 gap-1 sm:grid-cols-2'>
              {matchedRoutes.map((item) => (
                <Button
                  key={item.to}
                  type='button'
                  variant='ghost'
                  className='justify-between'
                  onClick={() => {
                    navigate({ to: item.to })
                    onOpenChange(false)
                  }}
                >
                  <span>{item.label}</span>
                  <span className='ws-mono text-xs text-muted-foreground'>{item.to}</span>
                </Button>
              ))}
            </div>
          )}
          <Separator />
          <div className='text-xs font-medium text-muted-foreground'>{copy.quickLanguage}</div>
          <div className='flex flex-wrap gap-2'>
            <Button
              type='button'
              size='sm'
              variant={activeLang === 'zh-CN' ? 'default' : 'outline'}
              onClick={() => {
                onSwitchLanguage('zh-CN')
                onOpenChange(false)
              }}
            >
              简体中文
            </Button>
            <Button
              type='button'
              size='sm'
              variant={activeLang === 'en' ? 'default' : 'outline'}
              onClick={() => {
                onSwitchLanguage('en')
                onOpenChange(false)
              }}
            >
              English
            </Button>
          </div>
          <div className='text-xs font-medium text-muted-foreground'>{copy.quickTheme}</div>
          <div className='flex flex-wrap gap-2'>
            {(['white-acrylic', 'black-acrylic', 'liquid-glass'] as const).map((themeId) => (
              <Button
                key={themeId}
                type='button'
                size='sm'
                variant='outline'
                onClick={() => {
                  onSwitchTheme(themeId)
                  onOpenChange(false)
                }}
              >
                {themeId === 'white-acrylic'
                  ? copy.whiteAcrylic
                  : themeId === 'black-acrylic'
                    ? copy.blackAcrylic
                    : copy.liquidGlass}
              </Button>
            ))}
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}

export function Shell() {
  const [state, setState] = useState<HostState>(emptyState)
  const [commandOpen, setCommandOpen] = useState(false)
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false)
  const [pluginFilter, setPluginFilter] = useState<PluginFilterValue>('all')
  const [pageHidden, setPageHidden] = useState(() => typeof document !== 'undefined' && document.hidden)
  const navigate = useNavigate()
  const navigateRef = useRef(navigate)
  navigateRef.current = navigate
  const pathname = useRouterState({ select: (s) => s.location.pathname })
  const pathnameRef = useRef(pathname)
  pathnameRef.current = pathname
  const resolvedPathname = useRouterState({ select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname })
  // Key the entrance to the route currently rendered by Outlet. Navigation starts
  // before that change and the resolved location can settle a render later.
  const renderedPathname = useRouterState({ select: (s) => s.matches.at(-1)?.pathname })
  const activeLang = resolveLanguage(state.language, state.systemLocale)
  const copy = copyFor(state.language, state.systemLocale)
  const activeTheme = effectiveTheme(state.theme)
  const uiStyle = useMemo(() => normalizeUiStyle(state.uiStyle), [state.uiStyle])
  const dark = isDarkAppearance(state.theme, uiStyle)
  const glass = glassSurface(state.theme, uiStyle)
  const [unavailable, setUnavailable] = useState(false)
  const pulsePage = pathname === '/' || pathname === '/telemetry'
  const pulse = pulsePage && !unavailable && state.run === 'live' && !state.paused && !state.protection?.locked
    ? state.plugins.find((item) => item.id === 'strata.pulse' && runningPhase(item) === 'running') : undefined
  // 曲线的寿命不超过当前宿主、实例和查看范围。离开两个页面、锁定或停用即释放。
  const pulseView = useMemo<PulseView>(() => ({}), [pulse?.pid])
  const checkLock = pulse && state.protection?.encrypted && state.protection.autoLockSecs > 0
  // 手动刷新时仍要识别锁定。GET /state 不发起新采样。
  const watchAccess = pathname === '/activity/shared' || pathname === '/activity/dependencies'
    || pathname === '/activity/security' || pathname === '/network'
  const refreshMs = watchAccess || checkLock ? 1000 : normalizeDashboard(state.dashboard).refreshMs
  const request = useRef(0)
  const applied = useRef(0)
  const previous = useRef<string | null>(null)
  const hydratedRef = useRef(false)
  const resumeAppliedRef = useRef(false)
  const wasResumeEligibleRef = useRef(false)
  const pendingResumeRouteRef = useRef<string | null>(null)
  const lastReportedResumeRef = useRef<string | null>(null)
  const refresh = useCallback(async () => {
    const id = ++request.current
    const next = await fetchHostState().catch(() => null)
    // 忽略晚到的旧状态，避免锁定或保存后又显示旧数据。
    if (id < applied.current) return
    applied.current = id
    setUnavailable(!next || next.run === 'not_observed')
    if (next && next.run !== 'not_observed') {
      if (!canResumeUiState(next)) {
        if (wasResumeEligibleRef.current) {
          setSidebarCollapsed(false)
          setPluginFilter('all')
        }
        wasResumeEligibleRef.current = false
        resumeAppliedRef.current = true
        hydratedRef.current = true
        pendingResumeRouteRef.current = null
        lastReportedResumeRef.current = null
      } else {
        wasResumeEligibleRef.current = true
        if (!resumeAppliedRef.current) {
          resumeAppliedRef.current = true
          const authorized = resolveAuthorizedUiResume(next)
          if (authorized) {
            const nextFilter = authorized.pluginFilter ?? 'all'
            setSidebarCollapsed(authorized.sidebarCollapsed)
            setPluginFilter(nextFilter)
            lastReportedResumeRef.current = JSON.stringify({
              route: authorized.route,
              sidebarCollapsed: authorized.sidebarCollapsed,
              pluginFilter: nextFilter,
            })
            if (authorized.route !== pathnameRef.current) {
              pendingResumeRouteRef.current = authorized.route
              void navigateRef.current({ to: authorized.route, replace: true })
            }
          } else {
            pendingResumeRouteRef.current = null
            lastReportedResumeRef.current = null
            setSidebarCollapsed(false)
            setPluginFilter('all')
          }
          hydratedRef.current = true
        }
      }
    }
    // 常见的空闲响应完全相同。仅缓存较小的比较值，避免重复渲染或常驻大段历史。
    const snapshot = next ? JSON.stringify(next) : null
    if (next && snapshot !== previous.current) setState(next)
    previous.current = snapshot && snapshot.length <= 65536 ? snapshot : null
  }, [])
  // Never copy field values to the host. Keep the current page if it has been edited,
  // a decision is in flight, or the host cannot confirm the same hide operation.
  useEffect(() => {
    const embedded = !!(window as Window & { chrome?: { webview?: unknown } }).chrome?.webview
    let edited = false
    let generation = 0
    const hold = () => { edited = true }
    const select = (event: Event) => {
      const target = event.target
      if (target instanceof Element && target.closest('[role="switch"], [role="checkbox"], [role="radio"], [role="combobox"], [contenteditable="true"]')) hold()
    }
    const confirmHidden = async (hide: number) => {
      if (edited || !canReleaseHiddenPage()) return
      const result = await postCommand<{ epoch?: string }>({ command: 'tray-hide' })
      const epoch = result.data?.epoch
      if (!result.ok || typeof epoch !== 'string' || generation !== hide ||
        !document.hidden || edited || !canReleaseHiddenPage()) return
      await postCommand({ command: 'tray-ready', epoch })
    }
    const syncVisibility = () => {
      const hidden = document.hidden
      if (hidden) document.documentElement.dataset.windowHidden = 'true'
      else delete document.documentElement.dataset.windowHidden
      setPageHidden(hidden)
      generation++
      if (hidden && embedded) void confirmHidden(generation)
    }
    const fields = ['input', 'change', 'compositionstart', 'paste']
    for (const event of fields) document.addEventListener(event, hold, true)
    document.addEventListener('click', select, true)
    document.addEventListener('visibilitychange', syncVisibility)
    syncVisibility()
    return () => {
      generation++
      delete document.documentElement.dataset.windowHidden
      for (const event of fields) document.removeEventListener(event, hold, true)
      document.removeEventListener('click', select, true)
      document.removeEventListener('visibilitychange', syncVisibility)
    }
  }, [pathname])

  const resumeEligible = !unavailable && canResumeUiState(state)

  useEffect(() => {
    if (!hydratedRef.current || !resumeEligible || pageHidden) return
    if (pendingResumeRouteRef.current !== null) {
      if (pathname === pendingResumeRouteRef.current) {
        pendingResumeRouteRef.current = null
      }
      return
    }
    if (!isOfficialRoute(pathname)) return
    const payload = { route: pathname, sidebarCollapsed, pluginFilter }
    const serialized = JSON.stringify(payload)
    if (serialized === lastReportedResumeRef.current) return
    const timer = window.setTimeout(() => {
      if (document.hidden) return
      lastReportedResumeRef.current = serialized
      void setUiResume(payload)
    }, 150)
    return () => window.clearTimeout(timer)
  }, [pathname, sidebarCollapsed, pluginFilter, resumeEligible, pageHidden])

  useEffect(() => {
    let stopped = false
    let timer: number | undefined
    async function poll() {
      window.clearTimeout(timer)
      if (document.hidden || stopped) return
      await refresh()
      if (!stopped && !document.hidden && refreshMs > 0) {
        timer = window.setTimeout(poll, refreshMs)
      }
    }
    void poll()
    document.addEventListener('visibilitychange', poll)
    return () => {
      stopped = true
      window.clearTimeout(timer)
      document.removeEventListener('visibilitychange', poll)
    }
  }, [refresh, refreshMs])

  useEffect(() => {
    const root = document.documentElement
    root.classList.toggle('dark', dark)
    root.dataset.theme = activeTheme
    root.dataset.backdrop = uiStyle.backdrop
    root.dataset.nativeChrome = state.nativeChrome ? 'true' : 'false'
    root.dataset.titlebar = uiStyle.titlebar
    root.dataset.sidebar = uiStyle.sidebar
    root.dataset.white = uiStyle.whitePreset
    root.dataset.black = uiStyle.blackPreset
    root.dataset.glass = uiStyle.glassPreset
    root.dataset.card = uiStyle.card
    root.dataset.table = uiStyle.table
    root.dataset.controls = uiStyle.controls
    root.dataset.hover = uiStyle.hover
    root.style.setProperty('--ws-radius-px', String(uiStyle.radiusPx))
    root.style.setProperty('--ws-blur-px', String(uiStyle.blurPx))
    root.style.setProperty('--ws-opacity', String(uiStyle.opacityPct / 100))
    root.lang = activeLang
    if (pageHidden) return
    let mounted: { destroy: () => void }[] = []
    const raf = window.requestAnimationFrame(() => {
      if (document.hidden) return
      if (activeTheme !== 'liquid-glass' && uiStyle.controls !== '8B') return
      const selector =
        activeTheme === 'liquid-glass'
          ? '[data-lens], .ws-sidebar, .ws-header-chrome, .ws-bento-card, .ws-card-glass'
          : '[data-lens]'
      const targets = Array.from(new Set(document.querySelectorAll<HTMLElement>(selector)))
      mounted = targets.flatMap((node) => {
        try {
          const isPill = node.classList.contains('ws-header-chrome')
          return [
            liquidGlass(node, {
              rim: isPill ? 24 : 30,
              edge: 1.15,
              power: 2.4,
              dispersion: 0.18,
            }),
          ]
        } catch {
          return []
        }
      })
    })
    return () => {
      window.cancelAnimationFrame(raf)
      for (const item of mounted) {
        try {
          item.destroy()
        } catch {
          /* ignore */
        }
      }
    }
  }, [activeTheme, activeLang, dark, pageHidden, pathname, state.nativeChrome, uiStyle])

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        setCommandOpen((prev) => !prev)
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [])

  const switchLanguage = useCallback(
    async (language: Language) => {
      await postCommand({ command: 'set-language', language })
      await refresh()
    },
    [refresh],
  )

  const switchTheme = useCallback(
    async (theme: ThemeName) => {
      await postCommand({ command: 'set-theme', theme })
      await refresh()
    },
    [refresh],
  )

  const toggleBackdrop = useCallback(async () => {
    const nextBackdrop = uiStyle.backdrop === 'desktop' ? 'aurora' : 'desktop'
    await postCommand({ command: 'set-ui-style', style: { ...uiStyle, backdrop: nextBackdrop } })
    await refresh()
  }, [refresh, uiStyle])

  const vaultSidebarLabel = !state.protection
    ? copy.officialGui
    : state.protection.encrypted
      ? state.protection.locked
        ? copy.vaultLocked
        : copy.vaultUnlocked
      : copy.vaultUnencrypted

  const pageLabel = useMemo(() => {
    switch (pathname) {
      case '/':
        return copy.overview
      case '/history/pulse':
        return activeLang === 'zh-CN' ? '性能历史' : 'Performance history'
      case '/history':
        return activeLang === 'zh-CN' ? '历史检索' : 'Saved history'
      case '/analytics':
        return activeLang === 'zh-CN' ? '统计分析仪表盘' : 'Analytics'
      case '/plugins':
        return copy.plugins
      case '/activity':
        return copy.activityNav
      case '/activity/shared':
        return copy.sharedActivity
      case '/activity/dependencies':
        return copy.dependencyView
      case '/activity/security':
        return copy.securityView
      case '/telemetry':
        return copy.telemetryNav
      case '/network':
        return copy.networkNav
      case '/disks':
        return copy.disksNav
      case '/filters':
        return copy.filters
      case '/tags':
        return copy.tags
      case '/scripts':
        return copy.scripts
      case '/storage':
        return copy.storageNav
      case '/service':
        return copy.service
      case '/self-usage':
        return copy.selfUsage
      case '/settings':
        return copy.settings
      case '/settings/capture-policy':
        return copy.capturePolicyNav
      default:
        return copy.product
    }
  }, [copy, pathname])

  const runBadge =
    state.run === 'live'
      ? state.paused
        ? copy.paused
        : copy.live
      : state.run === 'history'
        ? copy.history
        : copy.stopped

  const onDragMouseDown = useCallback(
    (event: React.MouseEvent<HTMLElement>) => {
      if (!state.nativeChrome || event.button !== 0) return
      const target = event.target as HTMLElement | null
      if (target?.closest('button, a, input, select, textarea, [role="button"]')) return
      void postCommand({ command: 'window-drag' })
    },
    [state.nativeChrome],
  )

  const windowControls = state.nativeChrome ? (
    <div className='ws-no-drag ws-window-controls'>
      <button
        type='button'
        className='ws-win-btn'
        aria-label={copy.winMinimize}
        onClick={() => void postCommand({ command: 'window-minimize' })}
      >
        <Minus className='size-3.5' />
      </button>
      <button
        type='button'
        className='ws-win-btn'
        aria-label={copy.winMaximize}
        onClick={() => void postCommand({ command: 'window-toggle-maximize' })}
      >
        <Square className='size-3' />
      </button>
      <button
        type='button'
        className='ws-win-btn close'
        aria-label={copy.winClose}
        onClick={async () => {
          await postCommand({ command: 'window-close-click' })
          await refresh()
        }}
      >
        <X className='size-3.5' />
      </button>
    </div>
  ) : null

  const isBentoHome = renderedPathname === '/' && state.onboarding.complete

  return (
    <HostContext.Provider value={{ state, refresh, pulseView, pluginFilter, setPluginFilter }}>
      <div aria-hidden='true' className='ws-backdrop' />
      <div className={`ws-app${sidebarCollapsed ? ' collapsed' : ''}`}>
        <OfficialSidebar
          copy={copy}
          activeLang={activeLang}
          user={state.user}
          theme={state.theme}
          uiStyle={uiStyle}
          runState={state.run}
          paused={state.paused}
          busy={pathname !== resolvedPathname}
          vaultLabel={vaultSidebarLabel}
          pathname={pathname}
        />

        <div className='ws-main-col'>
          {uiStyle.titlebar === '1B' && state.nativeChrome ? (
            <div
              className='ws-caption-strip ws-drag-region'
              onMouseDown={onDragMouseDown}
              onDoubleClick={() => void postCommand({ command: 'window-toggle-maximize' })}
            >
              <span className='font-medium text-muted-foreground'>{copy.product} · {copy.subtitle}</span>
              {windowControls}
            </div>
          ) : null}

          <header
            className={`${glass.className} ws-header-chrome`}
            data-kind={glass.kind}
            onMouseDown={onDragMouseDown}
            onDoubleClick={(event) => {
              if (!state.nativeChrome) return
              const target = event.target as HTMLElement | null
              if (target?.closest('button, a, input, [role="button"]')) return
              void postCommand({ command: 'window-toggle-maximize' })
            }}
          >
            <div className='ws-h-left ws-no-drag'>
              <button
                type='button'
                className='ws-icon-btn'
                aria-label={activeLang === 'zh-CN' ? '折叠侧边栏' : 'Toggle sidebar'}
                title={copy.quickNavigate}
                onClick={() => {
                  // 窄窗口没有侧栏，仍可用同一入口打开现有的页面导航。
                  if (document.querySelector<HTMLElement>('.ws-sidebar')?.offsetWidth) {
                    setSidebarCollapsed((prev) => !prev)
                  } else {
                    setCommandOpen(true)
                  }
                }}
              >
                <PanelLeft className='size-4' />
              </button>
              <span className='ws-route-title'>{pageLabel}</span>
              <Link to='/service' className={`ws-status-pill${state.run === 'live' && !state.paused ? ' live' : ''}`}>
                <span
                  className='ws-dot'
                  style={{
                    width: 6,
                    height: 6,
                    background: state.run === 'live' && !state.paused ? '#10b981' : '#94a3b8',
                  }}
                />
                <span>{runBadge}</span>
              </Link>
            </div>

            <div className='ws-h-center ws-no-drag'>
              <button
                type='button'
                className='ws-cmd-trigger'
                onClick={() => setCommandOpen(true)}
              >
                <span className='ws-cmd-trigger-text'>
                  <Search className='size-3.5 shrink-0' />
                  <span>
                    {activeLang === 'zh-CN'
                      ? '全局搜索进程 / 路径 / 注册表 / IP / 页面...'
                      : 'Search pages, processes, paths, settings...'}
                  </span>
                </span>
                <kbd>Ctrl K</kbd>
              </button>
            </div>

            <div className='ws-no-drag ws-header-actions'>
              <div className='ws-header-language ws-seg' role='group' aria-label={copy.language}>
                <button
                  type='button'
                  className={`ws-seg-btn${activeLang === 'zh-CN' ? ' active' : ''}`}
                  onClick={() => void switchLanguage('zh-CN')}
                  aria-label='切换到简体中文'
                >
                  中文
                </button>
                <button
                  type='button'
                  className={`ws-seg-btn${activeLang === 'en' ? ' active' : ''}`}
                  onClick={() => void switchLanguage('en')}
                  aria-label='Switch to English'
                >
                  EN
                </button>
              </div>

              <div className='ws-header-theme-seg ws-seg' role='group' aria-label={copy.theme}>
                {(['white-acrylic', 'black-acrylic', 'liquid-glass'] as const).map((themeId) => (
                  <button
                    key={themeId}
                    type='button'
                    className={`ws-seg-btn${activeTheme === themeId ? ' active' : ''}`}
                    onClick={() => void switchTheme(themeId)}
                  >
                    {themeId === 'white-acrylic'
                      ? activeLang === 'zh-CN'
                        ? '白磨砂'
                        : 'White'
                      : themeId === 'black-acrylic'
                        ? activeLang === 'zh-CN'
                          ? '黑磨砂'
                          : 'Black'
                        : activeLang === 'zh-CN'
                          ? '液态玻璃'
                          : 'Glass'}
                  </button>
                ))}
              </div>

              <button
                type='button'
                className='ws-header-backdrop ws-pill-btn hidden xl:inline-flex'
                onClick={() => void toggleBackdrop()}
              >
                {uiStyle.backdrop === 'desktop'
                  ? activeLang === 'zh-CN'
                    ? '背景: 桌面透底'
                    : 'Backdrop: Desktop'
                  : activeLang === 'zh-CN'
                    ? '背景: 极光壁纸'
                    : 'Backdrop: Aurora'}
              </button>

              {uiStyle.titlebar !== '1B' ? windowControls : null}
            </div>
          </header>
          <main id='content' className={`ws-main-glass${isBentoHome ? ' ws-main-bento' : ''}`}>
            {state.closePending ? (
              <Alert className='mb-3 shrink-0'>
                <ShieldAlert className='size-4' />
                <AlertTitle>{copy.closeDialogTitle}</AlertTitle>
                <AlertDescription className='flex flex-col gap-2'>
                  <span>{copy.closePending}</span>
                  <div className='flex flex-wrap gap-2'>
                    <Button
                      type='button'
                      size='sm'
                      onClick={async () => {
                        await postCommand({ command: 'set-close', close: 'tray' })
                        await refresh()
                      }}
                    >
                      {copy.closeTray}
                    </Button>
                    <Button
                      type='button'
                      size='sm'
                      variant='destructive'
                      onClick={async () => {
                        await postCommand({ command: 'set-close', close: 'exit' })
                        await refresh()
                      }}
                    >
                      {copy.closeExit}
                    </Button>
                  </div>
                </AlertDescription>
              </Alert>
            ) : null}

            {unavailable ? (
              <Alert variant='destructive' className='shrink-0'>
                <AlertDescription>
                  {state.storage === 'unavailable: session_busy' ? copy.sessionBusy : copy.stateFailed}
                  <Button variant='outline' size='sm' onClick={() => void refresh()}>{copy.refresh}</Button>
                </AlertDescription>
              </Alert>
            ) : isBentoHome ? (
              <Outlet />
            ) : (
              <MotionEntrance key={renderedPathname} entrance={uiStyle.entrance}>
                <Outlet />
              </MotionEntrance>
            )}
          </main>
        </div>
      </div>
      <CommandDialog
        open={commandOpen}
        onOpenChange={setCommandOpen}
        copy={copy}
        activeLang={activeLang}
        onSwitchLanguage={(lang) => void switchLanguage(lang)}
        onSwitchTheme={(theme) => void switchTheme(theme)}
      />
    </HostContext.Provider>
  )
}

function FolderButton({ onSelect }: { onSelect: (path: string) => void }) {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const [pending, setPending] = useState(false)
  const [failed, setFailed] = useState(false)
  if (!state.nativeChrome) return null
  async function select() {
    setPending(true)
    try {
      const result = await postCommand<{ path: string | null }>({ command: 'pick-folder' })
      setFailed(!result.ok)
      if (result.ok && result.data.path) onSelect(result.data.path)
    } finally {
      setPending(false)
    }
  }
  return (
    <div>
      <Button type='button' size='sm' variant='outline' disabled={pending} onClick={() => void select()}>{copy.browse}</Button>
      {failed ? <p role='alert'>{copy.stateFailed}</p> : null}
    </div>
  )
}

function ScopeForm({ copy, scope, dark }: { copy: Copy; scope: ScopeState; dark: boolean }) {
  const { notice, busy, run } = useCommandRunner()
  const [roots, setRoots] = useState(scope.roots.join('\n'))
  const [types, setTypes] = useState(scope.fileTypes.join('\n'))
  const [processes, setProcesses] = useState(scope.processes.join('\n'))
  const [software, setSoftware] = useState(scope.software.join('\n'))
  const [registry, setRegistry] = useState(scope.registry.join('\n'))
  const [interfaces, setInterfaces] = useState(scope.interfaces.join('\n'))
  const [watch, setWatch] = useState(scope.watchProcesses)

  return (
    <div className='flex flex-col gap-3'>
      <div>
        <h3 className='text-base font-semibold'>{copy.scopeTitle}</h3>
        <p className='text-sm text-muted-foreground'>{copy.scopeBody}</p>
      </div>
      <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
        <div className='flex flex-col gap-1.5'>
          <label className='flex flex-col gap-1.5 text-sm'>
            <span className='font-medium'>{copy.rootsLabel}</span>
            <Textarea className='ws-mono min-h-20' value={roots} onChange={(e) => setRoots(e.target.value)} />
          </label>
          <FolderButton onSelect={(path) => setRoots([...new Set([...linesFromText(roots), path])].join('\n'))} />
        </div>
        <label className='flex flex-col gap-1.5 text-sm'>
          <span className='font-medium'>{copy.typesLabel}</span>
          <Textarea className='ws-mono min-h-20' value={types} onChange={(e) => setTypes(e.target.value)} />
        </label>
        <label className='flex flex-col gap-1.5 text-sm'>
          <span className='font-medium'>{copy.processesLabel}</span>
          <Textarea className='ws-mono min-h-20' value={processes} onChange={(e) => setProcesses(e.target.value)} />
        </label>
        <label className='flex flex-col gap-1.5 text-sm'>
          <span className='font-medium'>{copy.softwareLabel}</span>
          <Textarea className='ws-mono min-h-20' value={software} onChange={(e) => setSoftware(e.target.value)} />
        </label>
        <label className='flex flex-col gap-1.5 text-sm'>
          <span className='font-medium'>{copy.registryLabel}</span>
          <Textarea className='ws-mono min-h-20' value={registry} onChange={(e) => setRegistry(e.target.value)} />
        </label>
        <label className='flex flex-col gap-1.5 text-sm'>
          <span className='font-medium'>{copy.interfacesLabel}</span>
          <Textarea className='ws-mono min-h-20' value={interfaces} onChange={(e) => setInterfaces(e.target.value)} />
        </label>
      </div>
      <div className='flex flex-wrap items-center gap-3'>
        <InkSwitch checked={watch} dark={dark} label={copy.watchProcesses} onChange={setWatch} />
        <span className='text-sm'>{copy.watchProcesses}</span>
      </div>
      <div>
        <Button
          type='button'
          disabled={busy}
          onClick={() =>
            void run({
              command: 'set-scope',
              roots: linesFromText(roots),
              fileTypes: linesFromText(types).map((item) => item.replace(/^\*?\./, '')),
              processes: linesFromText(processes),
              software: linesFromText(software),
              registry: linesFromText(registry),
              interfaces: linesFromText(interfaces),
              watchProcesses: watch || linesFromText(processes).length > 0,
            })
          }
        >
          {copy.saveScope}
        </Button>
      </div>
      {notice ? <p role='alert' className='text-sm text-destructive'>{notice}</p> : null}
    </div>
  )
}

function OnboardingPanel({ state, onBusyChange }: { state: HostState; onBusyChange?: (busy: boolean) => void }) {
  const activeLang = resolveLanguage(state.language, state.systemLocale)
  const copy = copyFor(state.language, state.systemLocale)
  const { notice, setNotice, busy, run } = useCommandRunner()
  const [selectedLang, setSelectedLang] = useState<Language>(activeLang)
  const [root, setRoot] = useState(state.selectedRoot ?? '')
  const [folder, setFolder] = useState('')
  const [custom, setCustom] = useState(false)
  const [starting, setStarting] = useState(false)
  const refresh = useRefreshState()
  const navigate = useNavigate()
  const [days, setDays] = useState('')
  const [boot, setBoot] = useState(state.settings.startAtLogin)
  const [password, setPassword] = useState('')
  const [lock, setLock] = useState('0')
  const [mcp, setMcp] = useState(state.onboarding.mcp)
  const [chosen, setChosen] = useState<string[]>(state.onboarding.optedIn)
  const card = cardSurface(state.theme)
  const step = state.onboarding.step === 'location' ? 'language' : state.onboarding.step
  const dark = effectiveTheme(state.theme) === 'black-acrylic'

  useEffect(() => {
    onBusyChange?.(starting || busy)
    return () => onBusyChange?.(false)
  }, [busy, onBusyChange, starting])

  useEffect(() => {
    setSelectedLang(activeLang)
  }, [activeLang])

  const steps = ['language', 'plugins', 'scope', 'retention', 'boot', 'encryption', 'mcp', 'baseline']
  const stepIdx = Math.max(0, steps.indexOf(step))

  async function quickStart() {
    if (starting || busy || !root.trim() || !folder.trim()) return
    setStarting(true)
    setNotice(null)
    try {
      const location = await postCommand({ command: 'choose-location', root: root.trim(), language: selectedLang })
      if (!location.ok) {
        setNotice(commandMessage(location.error, copy))
        return
      }
      // Never replace choices when reopening an existing workspace.
      const fresh = await fetchHostState()
      if (!fresh || fresh.onboarding.step !== 'plugins' || fresh.onboarding.optedIn.length) return
      for (const step of quickSteps(folder.trim())) {
        const next = await postCommand(step)
        if (!next.ok) {
          setNotice(commandMessage(next.error, copy))
          return
        }
      }
      await navigate({ to: '/telemetry' })
    } catch {
      setNotice(copy.stateFailed)
    } finally {
      await refresh()
      setStarting(false)
    }
  }

  function confirmRetention() {
    const value = retentionDays(days)
    if (value === undefined) {
      setNotice(copy.invalidDays)
      return
    }
    void run({ command: 'confirm-retention', days: value })
  }

  function encrypt() {
    const seconds = wholeNumber(lock, 0, 604800)
    if (seconds === undefined) {
      setNotice(copy.invalidLock)
      return
    }
    void run({ command: 'enable-encryption', password, autoLockSeconds: seconds })
  }

  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardHeader>
        <div className='flex flex-wrap items-center justify-between gap-2'>
          <div>
            <CardTitle>{copy.onboardingTitle}</CardTitle>
            <CardDescription>{copy.onboardingBody}</CardDescription>
          </div>
          <Badge variant='outline'>
            {!custom && step === 'language' ? copy.quickTitle : `${copy.onboardingProgress} ${stepIdx + 1} / ${steps.length}`}
          </Badge>
        </div>
      </CardHeader>
      <CardContent className='flex flex-col gap-4'>
        {step === 'language' && !custom ? (
          <div className='flex flex-col gap-3'>
            <p className='text-sm'>{copy.quickDetail}</p>
            <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
              <div className='flex flex-col gap-2'>
                <label className='flex flex-col gap-1.5 text-sm'>{copy.locationLabel}
                  <Input value={root} disabled={starting} onChange={(event) => setRoot(event.target.value)} />
                </label>
                <FolderButton onSelect={setRoot} />
              </div>
              <div className='flex flex-col gap-2'>
                <label className='flex flex-col gap-1.5 text-sm'>{copy.quickScope}
                  <Input value={folder} disabled={starting} onChange={(event) => setFolder(event.target.value)} />
                </label>
                <FolderButton onSelect={setFolder} />
              </div>
            </div>
            <p className='text-sm text-muted-foreground'>{copy.quickDefaults}</p>
            <div className='flex flex-wrap gap-2'>
              <Button type='button' disabled={starting || !root.trim() || !folder.trim()} onClick={() => void quickStart()}>{copy.quickAction}</Button>
              <Button type='button' variant='outline' disabled={starting} onClick={() => setCustom(true)}>{copy.advancedSetup}</Button>
            </div>
          </div>
        ) : null}
        {step === 'language' && custom ? (
          <div className='flex flex-col gap-4'>
            <div className='flex flex-col gap-2'>
              <h3 className='text-sm font-semibold'>{copy.languageSelectStepTitle}</h3>
              <p className='text-sm text-muted-foreground'>{copy.languageSelectStepBody}</p>
              <div className='flex flex-wrap gap-2'>
                <Button
                  type='button'
                  variant={selectedLang === 'zh-CN' ? 'default' : 'outline'}
                  onClick={() => {
                    setSelectedLang('zh-CN')
                    void run({ command: 'set-language', language: 'zh-CN' })
                  }}
                >
                  <Languages className='size-4' />
                  简体中文
                </Button>
                <Button
                  type='button'
                  variant={selectedLang === 'en' ? 'default' : 'outline'}
                  onClick={() => {
                    setSelectedLang('en')
                    void run({ command: 'set-language', language: 'en' })
                  }}
                >
                  <Languages className='size-4' />
                  English
                </Button>
                {state.systemLocale ? (
                  <Badge variant='secondary'>
                    {copy.systemLocaleLabel}: {state.systemLocale}
                  </Badge>
                ) : null}
              </div>
            </div>
            <label className='flex flex-col gap-1.5 text-sm'>
              <span className='font-medium'>{copy.locationLabel}</span>
              <Input
                value={root}
                onChange={(event) => setRoot(event.target.value)}
                placeholder='D:\WinStrataData'
              />
              <span className='text-xs text-muted-foreground'>{copy.locationHint}</span>
            </label>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={() =>
                  void run({ command: 'choose-location', root, language: selectedLang })
                }
              >
                {copy.useLocation}
              </Button>
              <FolderButton onSelect={setRoot} />
              <Button type='button' variant='outline' disabled={busy} onClick={() => setCustom(false)}>{copy.quickTitle}</Button>
              <Button
                type='button'
                variant='outline'
                disabled={busy}
                onClick={() =>
                  void run({ command: 'choose-location', root, skipLanguage: true })
                }
              >
                {copy.skipLanguage}
              </Button>
            </div>
          </div>
        ) : null}

        {step === 'plugins' ? (
          <div className='flex flex-col gap-3'>
            <p className='text-sm text-muted-foreground'>{copy.pluginsBody}</p>
            <div className='grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3'>
              {state.plugins
                .filter((plugin) => plugin.id !== 'strata.rescue')
                .map((plugin) => {
                  const checked = chosen.includes(plugin.id)
                  return (
                    <label
                      key={plugin.id}
                      className='flex items-start gap-2 rounded-lg border border-border/60 p-2.5 text-sm'
                    >
                      <Checkbox
                        checked={checked}
                        disabled={busy || !state.supportedMonitors.includes(plugin.id)}
                        onCheckedChange={(value) => {
                          setChosen((current) =>
                            value === true
                              ? [...current.filter((id) => id !== plugin.id), plugin.id]
                              : current.filter((id) => id !== plugin.id),
                          )
                        }}
                      />
                      <div className='flex min-w-0 flex-col'>
                        <span className='font-medium truncate'>{plugin.name}</span>
                        <span className='ws-mono text-xs text-muted-foreground'>
                          {plugin.id} · {plugin.availability === 'implementation_absent' ? copy.setupLater
                          : state.supportedMonitors.includes(plugin.id) ? plugin.availability : copy.pluginUnavailable}
                        </span>
                      </div>
                    </label>
                  )
                })}
            </div>
            <Alert>
              <ShieldAlert className='size-4' />
              <AlertTitle>{copy.rescue}</AlertTitle>
              <AlertDescription className='flex flex-wrap items-center justify-between gap-3 w-full'>
                <span>{copy.rescueBody}</span>
                <InkSwitch
                  checked={state.onboarding.rescue}
                  dark={dark}
                  label={copy.rescue}
                  onChange={(enabled) => void run({ command: 'set-rescue', enabled })}
                />
              </AlertDescription>
            </Alert>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={() =>
                  void run({
                    command: 'opt-in',
                    ids: chosen.filter((id) => id !== 'strata.rescue'),
                  })
                }
              >
                {copy.pluginsNext}
              </Button>
              <Button
                type='button'
                variant='outline'
                disabled={busy}
                onClick={() => void run({ command: 'skip-onboarding', step: 'plugins' })}
              >
                {copy.skipStep}
              </Button>
            </div>
          </div>
        ) : null}

        {step === 'scope' ? <ScopeForm key={JSON.stringify(state.onboarding.scope)} copy={copy} scope={state.onboarding.scope} dark={dark} /> : null}

        {step === 'retention' ? (
          <div className='flex flex-col gap-3'>
            <p className='text-sm text-muted-foreground'>{copy.retentionBody}</p>
            <label className='flex flex-col gap-1.5 text-sm max-w-xs'>
              <span className='font-medium'>{copy.retentionLabel}</span>
              <Input inputMode='numeric' value={days} onChange={(event) => setDays(event.target.value)} />
            </label>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={confirmRetention}
              >
                {copy.setupContinue}
              </Button>
              <Button
                type='button'
                variant='outline'
                disabled={busy}
                onClick={() => void run({ command: 'skip-onboarding', step: 'retention' })}
              >
                {copy.skipStep}
              </Button>
            </div>
          </div>
        ) : null}

        {step === 'boot' ? (
          <div className='flex flex-col gap-3'>
            <div className='flex items-center gap-3'>
              <InkSwitch checked={boot} dark={dark} label={copy.bootLabel} onChange={setBoot} />
              <span className='text-sm font-medium'>{copy.bootLabel}</span>
            </div>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={() => void run({ command: 'set-boot', startAtLogin: boot })}
              >
                {copy.setupContinue}
              </Button>
              <Button
                type='button'
                variant='outline'
                disabled={busy}
                onClick={() => void run({ command: 'skip-onboarding', step: 'boot' })}
              >
                {copy.skipStep}
              </Button>
            </div>
          </div>
        ) : null}

        {step === 'encryption' ? (
          <div className='flex flex-col gap-3'>
            <p className='text-sm text-muted-foreground'>{state.protection?.encrypted ? copy.retryEncryption : copy.encryptionBody}</p>
            <div className='grid grid-cols-1 gap-3 sm:grid-cols-2'>
              <label className='flex flex-col gap-1.5 text-sm'>
                <span className='font-medium'>{copy.encryptionPassword}</span>
                <Input
                  type='password'
                  value={password}
                  onChange={(event) => setPassword(event.target.value)}
                />
              </label>
              <label className='flex flex-col gap-1.5 text-sm'>
                <span className='font-medium'>{copy.autoLock}</span>
                <Input
                  inputMode='numeric'
                  disabled={state.protection?.encrypted}
                  value={state.protection?.encrypted ? state.protection.autoLockSecs : lock}
                  onChange={(event) => setLock(event.target.value)}
                />
              </label>
            </div>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={encrypt}
              >
                {copy.encryptionLabel}
              </Button>
              <Button
                type='button'
                variant='outline'
                disabled={busy || state.protection?.encrypted}
                onClick={() => void run({ command: 'skip-onboarding', step: 'encryption' })}
              >
                {copy.skipStep}
              </Button>
            </div>
          </div>
        ) : null}

        {step === 'mcp' ? (
          <div className='flex flex-col gap-3'>
            <div className='flex items-center gap-3'>
              <InkSwitch checked={mcp} dark={dark} label={copy.mcpLabel} onChange={setMcp} />
              <span className='text-sm font-medium'>{copy.mcpLabel}</span>
            </div>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={() => void run({ command: 'set-mcp', enabled: mcp })}
              >
                {copy.setupContinue}
              </Button>
              <Button
                type='button'
                variant='outline'
                disabled={busy}
                onClick={() => void run({ command: 'skip-onboarding', step: 'mcp' })}
              >
                {copy.skipStep}
              </Button>
            </div>
          </div>
        ) : null}

        {step === 'baseline' ? (
          <div className='flex flex-col gap-3'>
            <h3 className='text-base font-semibold'>{copy.baselineTitle}</h3>
            <p className='text-sm text-muted-foreground'>{copy.baselineBody}</p>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={() => void run({ command: 'build-baseline' })}
              >
                {copy.buildBaseline}
              </Button>
              <Button
                type='button'
                variant='outline'
                disabled={busy}
                onClick={() => void run({ command: 'skip-onboarding', step: 'baseline' })}
              >
                {copy.skipStep}
              </Button>
            </div>
          </div>
        ) : null}

        {notice ? <p role='alert' className='text-sm text-destructive'>{notice}</p> : null}
      </CardContent>
    </Card>
  )
}

function ModeControlPanel({ state }: { state: HostState }) {
  const copy = copyFor(state.language, state.systemLocale)
  const { notice, busy, run } = useCommandRunner()
  if (!state.onboarding.complete) {
    return <Link className='text-sm underline' to='/'>{copy.widgetsLater}</Link>
  }
  const locked = state.protection?.locked
  const blocked = busy || !state.protection || !!locked
  const live = state.run === 'live'
  const noScope = state.settings.monitoredRoots.length === 0
  return (
    <div className='flex flex-col gap-3'>
      <p className='text-sm text-muted-foreground'>{copy.modeBody}</p>
      {!state.protection ? <p role='alert'>{copy.stateFailed}</p> : null}
      {live && !state.paused && state.plugins.some((p) => p.id === 'strata.pulse' && p.phase === 'running') ? (
        <Link className='text-sm underline' to='/telemetry'>{copy.telemetryNav}</Link>
      ) : null}
      {locked || noScope ? (
        <Link className='text-sm underline' to='/settings'>
          {locked ? copy.unlockFirst : copy.missingScope}
        </Link>
      ) : null}
      <div className='flex flex-wrap gap-2'>
        <Badge variant='outline'>
          {copy.run}: {state.run || copy.stopped}
        </Badge>
        <Badge variant={state.paused ? 'secondary' : 'outline'}>
          {copy.paused}: {state.paused ? copy.yes : copy.no}
        </Badge>
        <Badge variant='outline'>
          {copy.collectors}: {state.collectors || copy.none}
        </Badge>
        <Badge variant='outline'>
          {copy.drivers}: {state.drivers || copy.serviceDown}
        </Badge>
      </div>
      <div className='flex flex-wrap gap-2'>
        <Button type='button' size='sm' disabled={blocked || live || noScope} onClick={() => void run({ command: 'start-live' })}>
          {copy.live}
        </Button>
        <Button type='button' size='sm' variant='outline' disabled={busy || !live || state.paused} onClick={() => void run({ command: 'pause' })}>
          {copy.pause}
        </Button>
        <Button type='button' size='sm' variant='outline' disabled={blocked || !live || !state.paused || noScope} onClick={() => void run({ command: 'resume' })}>
          {copy.resume}
        </Button>
        <Button type='button' size='sm' variant='outline' disabled={blocked || state.run === 'history'} onClick={() => void run({ command: 'enter-history' })}>
          {copy.history}
        </Button>
        <Button type='button' size='sm' variant='destructive' disabled={busy || state.run === 'stopped'} onClick={() => void run({ command: 'stop' })}>
          {copy.stopCollection}
        </Button>
      </div>
      <p className='text-xs text-muted-foreground'>{copy.noLossButton}</p>
      {state.markersNote && !locked ? <p className='text-xs text-destructive'>{state.markersNote}</p> : null}
      {locked || state.markersNote ? null : state.markers.length === 0 ? (
        <p className='text-sm text-muted-foreground'>{copy.emptyMarkers}</p>
      ) : (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>{copy.markerSequence}</TableHead>
              <TableHead>{copy.markerActivity}</TableHead>
              <TableHead>{copy.markerReason}</TableHead>
              <TableHead>{copy.markerReleaseDrivers}</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {state.markers.map((marker) => (
              <TableRow key={marker.sequence}>
                <TableCell className='ws-mono'>{marker.sequence}</TableCell>
                <TableCell>{marker.activity}</TableCell>
                <TableCell>{marker.reason}</TableCell>
                <TableCell>{marker.releaseDrivers ? copy.yes : copy.no}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
      {notice ? <p role='alert' className='text-sm text-destructive'>{notice}</p> : null}
    </div>
  )
}

export function OverviewPage() {
  const state = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const card = cardSurface(state.theme)
  const [editing, setEditing] = useState(false)
  const [setupBusy, setSetupBusy] = useState(false)
  const [viewMode, setViewMode] = useState<'bento' | 'classic'>('bento')
  const [dragId, setDragId] = useState<string | null>(null)
  const layout = normalizeDashboard(state.dashboard)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const uiStyle = normalizeUiStyle(state.uiStyle)
  const dark = isDarkAppearance(state.theme, uiStyle)

  const saveLayout = async (next: DashboardLayout) => {
    await postCommand({ command: 'set-dashboard', layout: next })
    await refresh()
  }

  const moveWidget = (id: string, delta: number) => {
    const idx = layout.widgets.indexOf(id)
    const target = idx + delta
    if (idx < 0 || target < 0 || target >= layout.widgets.length) return
    const next = [...layout.widgets]
    ;[next[idx], next[target]] = [next[target], next[idx]]
    void saveLayout({ ...layout, widgets: next })
  }

  const toggleWidget = (id: string) => {
    const hidden = layout.hidden.includes(id)
      ? layout.hidden.filter((item) => item !== id)
      : [...layout.hidden, id]
    void saveLayout({ ...layout, hidden })
  }

  const reorderDrop = (targetId: string) => {
    if (!dragId || dragId === targetId) return
    const list = [...layout.widgets]
    const from = list.indexOf(dragId)
    const to = list.indexOf(targetId)
    if (from < 0 || to < 0) return
    list.splice(from, 1)
    list.splice(to, 0, dragId)
    setDragId(null)
    void saveLayout({ ...layout, widgets: list })
  }

  const pluginStats = useMemo(() => {
    const optedIn = state.plugins.filter((plugin) => pluginChecked(state, plugin)).length
    const ready = state.plugins.filter(implemented).length
    const running = state.plugins.filter(runningPhase).length
    const absent = state.plugins.filter((p) => p.availability === 'implementation_absent').length
    const unobserved = state.plugins.length - ready - absent
    return {
      total: state.plugins.length,
      ready: unobserved ? '—' : ready,
      running: unobserved ? '—' : running,
      unobserved,
      optedIn,
      chart: [
        { name: copy.pluginsCountImplemented, value: ready },
        { name: copy.pluginsCountRunning, value: running },
        { name: copy.pluginsCountOptedIn, value: optedIn },
        { name: copy.pluginsFilterPlanned, value: absent },
      ],
    }
  }, [state, copy])

  const captureUsage = state.storageSummary?.capture?.usage
  const logsUsage = state.storageSummary?.logs?.usage
  const compact = layout.density === 'compact'

  const widgetTitle = (id: string) => {
    switch (id) {
      case 'workspace':
        return copy.widgetWorkspace
      case 'modes':
        return copy.widgetModes
      case 'plugins-summary':
        return copy.widgetPlugins
      case 'storage-guard':
        return copy.widgetStorage
      case 'service-telemetry':
        return copy.widgetService
      default:
        return id
    }
  }

  const visibleWidgets = editing
    ? layout.widgets
    : layout.widgets.filter((id) => !layout.hidden.includes(id))

  if (state.onboarding.complete) {
    return <OverviewBentoCockpit dark={dark} />
  }

  return (
    <section className='flex flex-col gap-4'>
      <div className='flex flex-wrap items-start justify-between gap-3'>
        <div>
          <h1 className='text-2xl font-semibold tracking-tight'>{copy.dashboardTitle}</h1>
          <p className='text-sm text-muted-foreground'>{copy.dashboardSubtitle}</p>
        </div>
      </div>

      {editing ? (
        <Card className={card.className} data-kind={card.kind} data-tray-hold='true'>
          <CardHeader>
            <CardTitle>{copy.dashboardCustomize}</CardTitle>
            <CardDescription>{copy.dashboardEmpty}</CardDescription>
            <CardAction>
              <Button
                type='button'
                size='sm'
                variant='outline'
                onClick={async () => {
                  await postCommand({ command: 'reset-dashboard' })
                  await refresh()
                }}
              >
                <RotateCcw className='size-3.5' />
                {copy.dashboardReset}
              </Button>
            </CardAction>
          </CardHeader>
          <CardContent className='flex flex-wrap items-center gap-4'>
            <div className='flex items-center gap-2 text-sm'>
              <span>{copy.dashboardDensity}</span>
              <Select
                value={layout.density}
                onValueChange={(value) =>
                  void saveLayout({
                    ...layout,
                    density: value === 'compact' ? 'compact' : 'comfortable',
                  })
                }
              >
                <SelectTrigger size='sm'>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value='comfortable'>{copy.dashboardComfortable}</SelectItem>
                  <SelectItem value='compact'>{copy.dashboardCompact}</SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div className='flex items-center gap-2 text-sm'>
              <span>{copy.dashboardRefresh}</span>
              <Select
                value={String(layout.refreshMs)}
                onValueChange={(value) =>
                  void saveLayout({
                    ...layout,
                    refreshMs: Number(value) as DashboardLayout['refreshMs'],
                  })
                }
              >
                <SelectTrigger size='sm'>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value='1000'>1s</SelectItem>
                  <SelectItem value='2000'>2s</SelectItem>
                  <SelectItem value='5000'>5s</SelectItem>
                  <SelectItem value='10000'>10s</SelectItem>
                  <SelectItem value='0'>{copy.dashboardManual}</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </CardContent>
        </Card>
      ) : null}

      {state.onboarding.complete ? null : <OnboardingPanel key={state.onboarding.step} state={state} onBusyChange={setSetupBusy} />}

      <div className='grid grid-cols-1 gap-4 lg:grid-cols-2'>
        {visibleWidgets.map((id) => {
          const isHidden = layout.hidden.includes(id)
          const idx = layout.widgets.indexOf(id)
          const styleObj = normalizeUiStyle(state.uiStyle)
          const darkMode = isDarkAppearance(state.theme, styleObj)
          return (
            <FadeUp key={id} delay={idx * 0.04} yOffset={12}>
              <HoverCardFrame hover={styleObj.hover}>
              <Card
                draggable={editing}
                onDragStart={() => setDragId(id)}
                onDragOver={(event) => {
                  if (editing) event.preventDefault()
                }}
                onDrop={() => reorderDrop(id)}
                className={`${cardSurface(state.theme, styleObj).className} ${compact ? 'py-4 gap-3' : ''} ${
                  isHidden ? 'opacity-60' : ''
                } ${id === 'modes' ? 'lg:col-span-2' : ''}`}
                data-kind={darkMode ? 'dark' : 'light'}
              >
                <CardHeader>
                  <CardTitle className='text-base'>{widgetTitle(id)}</CardTitle>
                  {editing ? (
                    <CardAction>
                      <div className='flex items-center gap-1'>
                        <Button
                          type='button'
                          size='icon-sm'
                          variant='ghost'
                          onClick={() => moveWidget(id, -1)}
                          aria-label={copy.dashboardMoveUp}
                        >
                          <ArrowUp className='size-3.5' />
                        </Button>
                        <Button
                          type='button'
                          size='icon-sm'
                          variant='ghost'
                          onClick={() => moveWidget(id, 1)}
                          aria-label={copy.dashboardMoveDown}
                        >
                          <ArrowDown className='size-3.5' />
                        </Button>
                        <Button
                          type='button'
                          size='icon-sm'
                          variant='ghost'
                          onClick={() => toggleWidget(id)}
                          aria-label={isHidden ? copy.dashboardVisible : copy.dashboardHidden}
                        >
                          {isHidden ? <EyeOff className='size-3.5' /> : <Eye className='size-3.5' />}
                        </Button>
                      </div>
                    </CardAction>
                  ) : null}
                </CardHeader>
                <CardContent className='flex flex-col gap-3'>
                  {id === 'workspace' ? (
                    <>
                      <div className='grid grid-cols-2 gap-2 text-sm'>
                        <div>
                          <div className='text-xs text-muted-foreground'>{copy.user}</div>
                          <div className='font-medium'>{state.user || copy.none}</div>
                        </div>
                        <div>
                          <div className='text-xs text-muted-foreground'>{copy.privilegeLabel}</div>
                          <div className='ws-mono text-xs'>{state.privilege || copy.none}</div>
                        </div>
                        <div className='col-span-2'>
                          <div className='text-xs text-muted-foreground'>{copy.selectedRootLabel}</div>
                          <div className='ws-mono text-xs break-all'>
                            {state.selectedRoot ?? copy.storageIdle}
                          </div>
                        </div>
                        <div className='col-span-2 flex flex-wrap items-center gap-2'>
                          <Badge variant='outline'>
                            {copy.vaultLabel}:{' '}
                            {!state.protection ? copy.unobserved : state.protection.encrypted
                              ? state.protection.locked
                                ? copy.vaultLocked
                                : copy.vaultUnlocked
                              : copy.vaultUnencrypted}
                          </Badge>
                          <Badge variant='secondary'>{state.selectedRoot ? state.storage : copy.storageIdle}</Badge>
                        </div>
                      </div>
                      <p className='text-xs text-muted-foreground'>{copy.recovery}</p>
                    </>
                  ) : null}

                  {id === 'modes' ? <ModeControlPanel state={state} /> : null}

                  {id === 'plugins-summary' ? (
                    <>
                      <div className='grid grid-cols-2 gap-2 sm:grid-cols-4'>
                        <div className='rounded-lg border border-border/60 p-2'>
                          <div className='text-xs text-muted-foreground'>{copy.pluginsCountTotal}</div>
                          <div className='ws-num text-lg font-semibold'>{pluginStats.total}</div>
                        </div>
                        <div className='rounded-lg border border-border/60 p-2'>
                          <div className='text-xs text-muted-foreground'>{copy.pluginsCountImplemented}</div>
                          <div className='ws-num text-lg font-semibold'>{pluginStats.ready}</div>
                        </div>
                        <div className='rounded-lg border border-border/60 p-2'>
                          <div className='text-xs text-muted-foreground'>{copy.pluginsCountRunning}</div>
                          <div className='ws-num text-lg font-semibold'>{pluginStats.running}</div>
                        </div>
                        <div className='rounded-lg border border-border/60 p-2'>
                          <div className='text-xs text-muted-foreground'>{copy.pluginsCountOptedIn}</div>
                          <div className='ws-num text-lg font-semibold'>{pluginStats.optedIn}</div>
                        </div>
                      </div>
                      {pluginStats.unobserved ? (
                        <p className='text-sm text-muted-foreground'>{copy.unobserved}</p>
                      ) : pluginStats.total > 0 ? (
                        <div className='h-40 w-full'>
                          <ResponsiveContainer width='100%' height='100%'>
                            <BarChart data={pluginStats.chart} margin={{ top: 8, right: 8, left: -16, bottom: 0 }}>
                              <CartesianGrid strokeDasharray='3 3' opacity={0.25} />
                              <XAxis dataKey='name' tick={{ fontSize: 11 }} />
                              <YAxis allowDecimals={false} tick={{ fontSize: 11 }} />
                              <ChartTooltip />
                              <Bar dataKey='value' fill='var(--chart-1)' radius={[6, 6, 0, 0]} />
                            </BarChart>
                          </ResponsiveContainer>
                        </div>
                      ) : null}
                      <div>
                        <Button type='button' size='sm' variant='outline' asChild>
                          <Link to='/plugins'>{copy.plugins}</Link>
                        </Button>
                      </div>
                    </>
                  ) : null}

                  {id === 'storage-guard' ? (
                    <div className='flex flex-col gap-3'>
                      <div className='flex flex-wrap gap-2'>
                        <Badge variant={state.storageSummary?.pending ? 'destructive' : 'secondary'}>
                          {!state.storageSummary ? copy.unobserved : state.storageSummary.pending ? copy.storagePending : copy.storageQuiet}
                        </Badge>
                        <Badge variant='outline'>
                          {copy.storageUsage}: {formatBytes(captureUsage)} / {formatBytes(logsUsage)}
                        </Badge>
                      </div>
                      <p className='text-xs text-muted-foreground'>{copy.storageBody}</p>
                      <div className='flex flex-wrap gap-2'>
                        <Button type='button' size='sm' variant='outline' asChild>
                          <Link to='/storage'>{copy.storageNav}</Link>
                        </Button>
                        <Button type='button' size='sm' variant='outline' asChild>
                          <Link to='/disks'>{copy.disksNav}</Link>
                        </Button>
                      </div>
                    </div>
                  ) : null}

                  {id === 'service-telemetry' ? (
                    <div className='flex flex-col gap-3'>
                      <div className='flex items-center gap-3'>
                        {state.service.startsWith('connected') ? null : setupBusy ? (
                          styleObj.loader === 'signal-return' ? (
                            <SignalReturn dark={darkMode} label={copy.service} />
                          ) : (
                            <SmartLoader loaderKey={styleObj.loader} dark={darkMode} size={72} label={copy.service} />
                          )
                        ) : (
                          <Server className='size-5 shrink-0 text-muted-foreground' aria-hidden='true' />
                        )}
                        <div className='min-w-0 text-sm'>
                          <div className='font-medium truncate'>{state.service || copy.serviceDown}</div>
                          <div className='ws-mono text-xs text-muted-foreground'>
                            {copy.collectors}: {state.collectors || copy.none}
                          </div>
                        </div>
                      </div>
                      <div className='flex flex-wrap gap-2'>
                        <Button type='button' size='sm' variant='outline' asChild>
                          <Link to='/service'>{copy.service}</Link>
                        </Button>
                        <Button type='button' size='sm' variant='outline' asChild>
                          <Link to='/network'>{copy.networkNav}</Link>
                        </Button>
                        <Button type='button' size='sm' variant='outline' asChild>
                          <Link to='/telemetry'>{copy.telemetryNav}</Link>
                        </Button>
                      </div>
                    </div>
                  ) : null}
                </CardContent>
              </Card>
              </HoverCardFrame>
            </FadeUp>
          )
        })}
      </div>
    </section>
  )
}

const marketIcons: Record<string, typeof Activity> = {
  'strata.pulse': Activity,
  'strata.net': Network,
  'strata.trace': Search,
  'strata.apps': LayoutDashboard,
  'strata.registry': Settings,
  'strata.env': SlidersHorizontal,
  'strata.process': Cpu,
  'strata.services': Server,
  'strata.startup': ArrowUp,
  'strata.security': ShieldAlert,
  'strata.snapshot': Download,
  'strata.rules': SlidersHorizontal,
  'strata.health': Activity,
  'strata.timeline': History,
  'strata.budget': PieChart,
  'strata.mcp': Blocks,
  'strata.filter': Filter,
  'strata.disk': HardDrive,
  'strata.script': SquareTerminal,
  'strata.dependency': Network,
  'strata.trust': Lock,
  'strata.update': RefreshCw,
  'strata.tag': Tags,
  'strata.storage': HardDrive,
}

type SamplerStatus = {
  samples: string
  phase: 'paused' | 'running'
  quality: 'ok' | 'waiting' | 'partial' | 'unavailable'
}

function SamplerControls({
  plugin, busy, onChange,
}: {
  plugin: PluginInfo
  busy: boolean
  onChange: (pause: boolean) => void
}) {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const { id, pid } = plugin
  const phase = runningPhase(plugin)
  const [status, setStatus] = useState<SamplerStatus | null>()
  const live = state.run === 'live' && !state.paused
  const accessible = !!state.protection && !state.protection.locked
  const scope = state.onboarding.scope
  const missing = !scope.roots.length || (id === 'strata.process' && !scope.watchProcesses && !scope.processes.length)
  const active = accessible && !missing && live && !!phase && !!pid

  useEffect(() => {
    setStatus(undefined)
    if (!active) return
    let timer: number | undefined
    let current: AbortController | undefined
    const read = async () => {
      window.clearTimeout(timer)
      current?.abort()
      if (document.hidden) return
      const request = new AbortController()
      current = request
      const { ok, data } = await postCommand<SamplerStatus>({ command: 'sampler-status', plugin: id, pid }, request.signal)
      if (request.signal.aborted) return
      setStatus(ok && data.phase === phase ? data : null)
      if (phase === 'running') timer = window.setTimeout(read, 2000)
    }
    void read()
    document.addEventListener('visibilitychange', read)
    return () => {
      window.clearTimeout(timer)
      current?.abort()
      document.removeEventListener('visibilitychange', read)
    }
  }, [active, phase, id, pid])

  if (!accessible) return <Link className='text-xs underline text-primary' to='/settings'>{copy.unlockFirst}</Link>
  if (missing) {
    return (
      <Link className='text-xs underline text-primary' to='/settings'>
        {scope.roots.length ? copy.watchProcesses : copy.missingScope}
      </Link>
    )
  }
  const pause = phase === 'running'
  return (
    <div className='flex min-w-0 flex-col gap-2 text-xs'>
      <p className='text-muted-foreground'>{id === 'strata.process' ? copy.processSamplerNote : copy.samplerNote}</p>
      {active ? (
        <>
          <div className='flex flex-wrap items-center justify-between gap-2'>
            <span>{copy.samplerCount} <output className='ws-mono font-semibold' aria-label={copy.samplerCount}>{status?.samples ?? '—'}</output></span>
            <Button type='button' variant='outline' size='sm' disabled={busy} onClick={() => onChange(pause)}>
              {pause ? copy.samplerPause : copy.samplerResume}
            </Button>
          </div>
          {status === null || status?.quality === 'unavailable' ? (
            <p role='alert' className='text-destructive'>{copy.samplerRetry}</p>
          ) : (
            <p className='text-muted-foreground'>
              {phase === 'paused' ? copy.samplerPaused : !status || status.quality === 'waiting' ? copy.loading
                : status.quality === 'partial' ? copy.samplerLimited : copy.samplerLive}
            </p>
          )}
        </>
      ) : plugin.enabled ? (
        live ? <p role='alert' className='text-destructive'>{copy.samplerRetry}</p> : (
          <Link className='underline text-primary' to='/service'>{state.paused ? copy.resume : copy.live} · {copy.service}</Link>
        )
      ) : null}
    </div>
  )
}

export function PluginsPage() {
  const state = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const { notice, setNotice, run, busy } = useCommandRunner()
  const [reloadingId, setReloadingId] = useState<string | null>(null)
  const [reloadStatus, setReloadStatus] = useState<{ ok: boolean; text: string } | null>(null)
  const feedback = useRef<HTMLDivElement>(null)
  const details = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if ((notice || reloadStatus) && !busy && !reloadingId) {
      feedback.current?.scrollIntoView({ block: 'nearest' })
    }
  }, [busy, notice, reloadStatus, reloadingId])
  const { pluginFilter, setPluginFilter } = useContext(HostContext)
  const uiStyle = normalizeUiStyle(state.uiStyle)
  const card = cardSurface(state.theme, uiStyle)
  const [search, setSearch] = useState('')
  const tab = pluginFilter === 'opted_in' ? 'opted' : pluginFilter
  const setTab = (value: string) => {
    const next: PluginFilterValue =
      value === 'opted'
        ? 'opted_in'
        : value === 'implemented' || value === 'planned'
          ? value
          : 'all'
    setPluginFilter(next)
  }
  const [selectedId, setSelectedId] = useState<string>('')

  const batch = useMemo(
    () => state.plugins.filter((plugin) => plugin.id !== 'strata.rescue'),
    [state.plugins],
  )

  const pluginSummary = useMemo(() => {
    let running = 0
    let needScope = 0
    let disabled = 0
    for (const plugin of batch) {
      if (runningPhase(plugin) !== null) {
        running += 1
      } else if (pluginToggle(state, plugin) === 'scope') {
        needScope += 1
      } else if (!pluginChecked(state, plugin)) {
        disabled += 1
      }
    }
    return { total: batch.length, running, needScope, disabled }
  }, [batch, state])

  const scopeLabel = useCallback(
    (missing: ReturnType<typeof pluginScopeMissing>) =>
      missing
        .map((item) =>
          item === 'roots'
            ? copy.pluginsScopeNeedRoots
            : item === 'interfaces'
              ? copy.pluginsScopeNeedInterfaces
              : copy.pluginsScopeNeedProcess,
        )
        .join(zh ? '、' : ', '),
    [copy, zh],
  )

  const handleReload = useCallback(
    async (plugin: PluginInfo) => {
      if (plugin.id === 'strata.rescue' || reloadingId) return
      setReloadingId(plugin.id)
      setReloadStatus(null)
      setNotice(null)
      try {
        const result = await postCommand<{ ok?: boolean; plugin?: PluginInfo; code?: string }>({
          command: 'reload-plugin',
          plugin: plugin.id,
        })
        await refresh()
        if (result.ok) {
          const updated = result.data?.plugin ?? plugin
          const pidLabel = updated.pid != null ? String(updated.pid) : copy.pluginReloadInProcess
          setReloadStatus({
            ok: true,
            text: zh
              ? `${copy.pluginReloadSuccess}：${updated.name}（${updated.phase}，PID ${pidLabel}）`
              : `${copy.pluginReloadSuccess} ${updated.name} (${updated.phase}, PID ${pidLabel})`,
          })
        } else {
          const message =
            result.data?.code === 'control_busy'
              ? copy.pluginFileBusy
              : commandMessage(result.error, copy) || copy.pluginReloadFailed
          setReloadStatus({
            ok: false,
            text: zh
              ? `${copy.pluginReloadFailed}：${message}`
              : `${copy.pluginReloadFailed}: ${message}`,
          })
        }
      } finally {
        setReloadingId(null)
      }
    },
    [copy, refresh, reloadingId, setNotice, zh],
  )

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase()
    return batch.filter((plugin) => {
      if (q && !plugin.id.toLowerCase().includes(q) && !plugin.name.toLowerCase().includes(q) && !String(plugin.plan).includes(q)) {
        return false
      }
      if (tab === 'implemented') {
        return implemented(plugin)
      }
      if (tab === 'planned') {
        return plugin.availability === 'implementation_absent'
      }
      if (tab === 'opted') {
        return pluginChecked(state, plugin)
      }
      return true
    })
  }, [batch, search, tab, state])

  const selectedPlugin = filtered.find((p) => p.id === selectedId) ?? filtered[0] ?? batch[0] ?? null
  const inspectPlugin = (id: string) => {
    setSelectedId(id)
    requestAnimationFrame(() => {
      details.current?.focus({ preventScroll: true })
      details.current?.scrollIntoView({ block: 'nearest' })
    })
  }

  return (
    <section className='flex flex-col gap-4 min-w-0'>
      <div className='flex flex-col gap-2 min-w-0'>
        <h1 className='text-2xl font-semibold'>{copy.plugins}</h1>
        <p className='text-sm text-muted-foreground'>{copy.pluginsSwitch}</p>
        {batch.length > 0 ? (
          <div className='flex flex-wrap items-center gap-2 min-w-0'>
            <Badge variant='outline'>
              {copy.pluginsSummarySelectable}: {pluginSummary.total}
            </Badge>
            <Badge variant={pluginSummary.running > 0 ? 'default' : 'secondary'}>
              {copy.pluginsSummaryRunning}: {pluginSummary.running}
            </Badge>
            <Badge variant={pluginSummary.needScope > 0 ? 'secondary' : 'outline'}>
              {copy.pluginsSummaryScope}: {pluginSummary.needScope}
            </Badge>
            <Badge variant='outline'>
              {copy.pluginsSummaryDisabled}: {pluginSummary.disabled}
            </Badge>
            <span className='text-xs text-muted-foreground'>
              {state.onboarding.rescue ? copy.pluginsSummaryRescueOn : copy.pluginsSummaryRescueOff}
            </span>
          </div>
        ) : null}
        {state.protection?.locked ? <Link to='/settings' className='text-sm underline'>{copy.unlockFirst}</Link> : null}
      </div>

      <Card className={card.className} data-kind={card.kind}>
        <CardContent className='flex flex-col gap-4 pt-6 min-w-0'>
          <div className='flex flex-wrap items-center justify-between gap-3'>
            <Input
              className='max-w-sm'
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              placeholder={copy.pluginsSearch}
            />
            <Tabs value={tab} onValueChange={setTab} className='min-w-0 max-w-full'>
              <TabsList className='h-auto max-w-full flex-wrap'>
                <TabsTrigger value='all'>{copy.pluginsFilterAll}</TabsTrigger>
                <TabsTrigger value='implemented'>{copy.pluginsFilterImplemented}</TabsTrigger>
                <TabsTrigger value='planned'>{copy.pluginsFilterPlanned}</TabsTrigger>
                <TabsTrigger value='opted'>{copy.pluginsFilterOptedIn}</TabsTrigger>
              </TabsList>
            </Tabs>
          </div>

          {state.plugins.length === 0 ? (
            <p className='text-sm text-muted-foreground'>{copy.pluginsEmpty}</p>
          ) : (
            <div className='ws-plugins-grid-layout flex flex-col gap-4 min-w-0'>
              {/* Square Tile Grid (Click any tile to inspect built-in info) */}
              <div className='ws-plugin-tile-grid min-w-0'>
                {filtered.map((plugin) => {
                  const optedIn = pluginChecked(state, plugin)
                  const tileAction = pluginToggle(state, plugin)
                  const tileMissing = tileAction === 'scope' ? pluginScopeMissing(state, plugin.id) : []
                  const isRunning = runningPhase(plugin) === 'running'
                  const isPaused = runningPhase(plugin) === 'paused'
                  const active = selectedPlugin?.id === plugin.id
                  const Icon = Object.hasOwn(marketIcons, plugin.id) ? marketIcons[plugin.id] : Blocks
                  return (
                    <button
                      key={plugin.id}
                      type='button'
                      className={`ws-plugin-tile${active ? ' active' : ''}`}
                      title={
                        tileMissing.length > 0
                          ? `${copy.pluginsScopeMissingPrefix} ${scopeLabel(tileMissing)}`
                          : plugin.name
                      }
                      aria-controls='plugin-details'
                      aria-pressed={active}
                      onClick={() => inspectPlugin(plugin.id)}
                    >
                      <span
                        className={`ws-tile-dot ${isRunning ? 'run' : isPaused ? 'pause' : 'off'}`}
                        title={plugin.phase}
                      />
                      <Icon className='size-5' aria-hidden='true' />
                      <span className='max-w-full text-xs font-semibold leading-tight wrap-anywhere'>
                        {plugin.name.startsWith('Strata')
                          ? <>Strata<wbr />{plugin.name.slice(6)}</>
                          : plugin.name}
                      </span>
                      <span className='ws-mono text-[10px] text-muted-foreground'>
                        {plugin.plan ? `PR ${plugin.plan}` : plugin.id}
                      </span>
                      {optedIn ? (
                        <Badge className='text-[9px] px-1.5 py-0'>{zh ? '已选' : 'On'}</Badge>
                      ) : tileAction === 'scope' ? (
                        <Badge variant='outline' className='text-[9px] px-1.5 py-0 max-w-full truncate'>
                          {copy.pluginsSummaryScope}
                        </Badge>
                      ) : null}
                    </button>
                  )
                })}
              </div>

              {/* Right Built-In Info & Real Opt-In Control Drawer */}
              {selectedPlugin ? (() => {
                const optedIn = pluginChecked(state, selectedPlugin)
                const route = pluginRoute(selectedPlugin.id)
                const action = pluginToggle(state, selectedPlugin)
                const selectedMissing = action === 'scope' ? pluginScopeMissing(state, selectedPlugin.id) : []
                const canToggle =
                  !busy &&
                  !reloadingId &&
                  state.onboarding.complete &&
                  !!state.protection &&
                  !state.protection.locked &&
                  (action === 'enable' || action === 'disable')
                const canReload =
                  selectedPlugin.id !== 'strata.rescue' &&
                  !busy &&
                  !reloadingId &&
                  state.onboarding.complete &&
                  !!state.protection &&
                  !state.protection.locked &&
                  (selectedPlugin.phase === 'running' || selectedPlugin.phase === 'paused')
                return (
                  <div
                    ref={details}
                    id='plugin-details'
                    tabIndex={-1}
                    role='region'
                    aria-label={selectedPlugin.name}
                    className='rounded-2xl border border-border/70 p-4 flex flex-col gap-3 bg-background/35 min-w-0'
                  >
                    <div className='flex flex-wrap items-start justify-between gap-2 min-w-0'>
                      <div className='min-w-0'>
                        <div className='text-base font-semibold wrap-anywhere'>{selectedPlugin.name}</div>
                        <div className='ws-mono text-xs text-muted-foreground break-all'>{selectedPlugin.id}</div>
                      </div>
                      <Badge
                        variant={
                          selectedPlugin.availability === 'implementation_absent'
                            ? 'outline'
                            : selectedPlugin.availability === 'ready'
                              ? 'default'
                              : 'secondary'
                        }
                      >
                        {selectedPlugin.availability}
                      </Badge>
                    </div>

                    <div className='grid grid-cols-2 gap-2 text-xs'>
                      <div className='rounded-lg border border-border/50 p-2 min-w-0'>
                        <div className='text-muted-foreground'>{copy.pluginsColPlan}</div>
                        <div className='ws-mono font-semibold mt-0.5'>{selectedPlugin.plan || '-'}</div>
                      </div>
                      <div className='rounded-lg border border-border/50 p-2 min-w-0'>
                        <div className='text-muted-foreground'>{copy.pluginsColPhase}</div>
                        <div className='ws-mono font-semibold mt-0.5 break-all'>
                          {selectedPlugin.phase}
                          {selectedPlugin.pid ? ` (${selectedPlugin.pid})` : ''}
                        </div>
                      </div>
                      <div className='rounded-lg border border-border/50 p-2 min-w-0'>
                        <div className='text-muted-foreground'>{copy.pluginsColGrants}</div>
                        <div className='ws-mono font-semibold mt-0.5'>
                          {selectedPlugin.grants.length}/{selectedPlugin.grants.length + selectedPlugin.pending.length}
                        </div>
                      </div>
                      <div className='rounded-lg border border-border/50 p-2 min-w-0'>
                        <div className='text-muted-foreground'>{zh ? '插件类型' : 'Kind'}</div>
                        <div className='ws-mono font-semibold mt-0.5'>{selectedPlugin.kind || 'builtin'}</div>
                      </div>
                    </div>

                    {selectedPlugin.grants.length > 0 ? (
                      <div className='flex flex-col gap-1 min-w-0'>
                        <span className='text-xs text-muted-foreground'>{copy.pluginsColGrants}</span>
                        <div className='flex flex-wrap gap-1'>
                          {selectedPlugin.grants.map((g) => (
                            <Badge key={g} variant='outline' className='ws-mono text-[10px] break-all'>{g}</Badge>
                          ))}
                        </div>
                      </div>
                    ) : null}

                    {action === 'scope' ? (
                      <Alert className='py-2.5'>
                        <ShieldAlert className='size-4' />
                        <AlertDescription className='flex flex-col gap-1 text-xs'>
                          <span>
                            {copy.pluginsScopeMissingPrefix} {scopeLabel(selectedMissing)}
                          </span>
                          <Link
                            className='underline font-medium text-primary w-fit max-w-full'
                            to='/settings'
                            title={copy.pluginsScopeGoSettings}
                          >
                            {selectedMissing.includes('process') ? copy.watchProcesses : copy.pluginsScope}
                          </Link>
                        </AlertDescription>
                      </Alert>
                    ) : isSampler(selectedPlugin.id) && (action === 'enable' || action === 'disable') ? (
                      <SamplerControls
                        key={`${selectedPlugin.id}-${selectedPlugin.pid}-${selectedPlugin.phase}`}
                        plugin={selectedPlugin}
                        busy={busy || !!reloadingId}
                        onChange={(pause) => {
                          setReloadStatus(null)
                          void run({
                            command: pause ? 'pause-sampler' : 'resume-sampler',
                            plugin: selectedPlugin.id,
                            pid: selectedPlugin.pid,
                          })
                        }}
                      />
                    ) : action === 'pending' || action === 'unavailable' ? (
                      <p className='text-xs text-muted-foreground'>
                        {action === 'pending'
                          ? `${copy.pluginNeeded} · ${selectedPlugin.pending.join(', ')}`
                          : selectedPlugin.availability === 'implementation_absent'
                            ? copy.setupLater
                            : copy.pluginUnavailable}
                      </p>
                    ) : null}

                    {selectedPlugin.id === 'strata.process' ? (
                      <>
                        <Link className='text-xs underline text-primary' to='/activity/shared'>{copy.sharedActivity}</Link>
                        <Link className='text-xs underline text-primary' to='/activity/dependencies'>{copy.dependencyView}</Link>
                        <Link className='text-xs underline text-primary' to='/activity/security'>{copy.securityView}</Link>
                      </>
                    ) : selectedPlugin.id === 'strata.services' || selectedPlugin.id === 'strata.startup' ? (
                      <>
                        <Link className='text-xs underline text-primary' to='/activity/security'>{copy.securityView}</Link>
                        <Link className='text-xs underline text-primary' to='/activity/dependencies'>{copy.dependencyView}</Link>
                      </>
                    ) : null}
                    <Separator />

                    <div className='flex flex-wrap items-center justify-between gap-2'>
                      <label className='flex items-center gap-2 text-sm font-medium'>
                        <Checkbox
                          aria-label={selectedPlugin.name}
                          disabled={!canToggle}
                          checked={optedIn}
                          onCheckedChange={(checked) => {
                            setReloadStatus(null)
                            const ids =
                              checked === true
                                ? [
                                    ...state.onboarding.optedIn.filter(
                                      (id) => id !== 'strata.rescue' && id !== selectedPlugin.id,
                                    ),
                                    selectedPlugin.id,
                                  ]
                                : state.onboarding.optedIn.filter(
                                    (id) => id !== selectedPlugin.id && id !== 'strata.rescue',
                                  )
                            void run({ command: 'opt-in', ids, changed: selectedPlugin.id })
                          }}
                        />
                        <span>{optedIn ? copy.pluginsActive : copy.pluginsOff}</span>
                      </label>
                      <div className='flex flex-wrap items-center gap-2'>
                        <Button
                          type='button'
                          size='sm'
                          variant='outline'
                          disabled={!canReload}
                          onClick={() => void handleReload(selectedPlugin)}
                        >
                          <RefreshCw className={`size-3.5${reloadingId === selectedPlugin.id ? ' animate-spin' : ''}`} />
                          {reloadingId === selectedPlugin.id ? copy.pluginReloading : copy.pluginReload}
                        </Button>
                        {route ? (
                          <Button type='button' size='sm' variant='outline' asChild>
                            <Link to={route}>{copy.pluginsOpenPage}</Link>
                          </Button>
                        ) : null}
                      </div>
                    </div>
                  </div>
                )
              })() : null}
            </div>
          )}
        </CardContent>
      </Card>

      {notice ? (
        <Alert ref={feedback} variant='destructive' className='shrink-0'>
          <AlertDescription>{notice}</AlertDescription>
        </Alert>
      ) : reloadStatus ? (
        <Alert
          ref={feedback}
          variant={reloadStatus.ok ? 'default' : 'destructive'}
          className='shrink-0'
        >
          <AlertDescription>{reloadStatus.text}</AlertDescription>
        </Alert>
      ) : null}

      <Alert>
        <ShieldAlert className='size-4' />
        <AlertTitle>{copy.rescue}</AlertTitle>
        <AlertDescription className='flex flex-wrap items-center justify-between gap-4 w-full'>
          <div>
            <p>{copy.rescueBody}</p>
            <p className='text-xs'>{copy.rescueWarning}</p>
          </div>
          <SmartSwitch
            switchStyle={normalizeUiStyle(state.uiStyle).switchStyle}
            checked={state.onboarding.rescue}
            dark={isDarkAppearance(state.theme, normalizeUiStyle(state.uiStyle))}
            label={copy.rescue}
            onChange={(enabled) => {
              setReloadStatus(null)
              void run({ command: 'set-rescue', enabled })
            }}
          />
        </AlertDescription>
      </Alert>
    </section>
  )
}

export function ServicePage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const uiStyle = normalizeUiStyle(state.uiStyle)
  const card = cardSurface(state.theme, uiStyle)
  const dark = isDarkAppearance(state.theme, uiStyle)
  const connected = state.service.startsWith('connected')
  const runningPlugins = state.plugins.filter((p) => p.phase === 'running' || p.pid != null)
  const serviceSummary = connected
    ? state.service
    : zh
      ? '用户态本地控制面运行中（未安装独立 Windows 系统服务，零内核驱动）'
      : 'User-mode local control plane active (standalone Windows service not installed; zero kernel drivers)'

  return (
    <section className='flex flex-col gap-3'>
      <div className='ws-page-head glass ws-card-glass' data-kind={card.kind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>{copy.service}</h1>
            <Badge variant={connected ? 'default' : 'secondary'}>{connected ? (zh ? '系统服务已连接' : 'Service Connected') : (zh ? '用户态独立运行' : 'User-Mode Local')}</Badge>
            <Badge variant='outline'>{state.run}</Badge>
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>{copy.honestStateNote}</p>
        </div>
      </div>

      <div className='ws-grid-2col'>
        <Card className={card.className} data-kind={card.kind}>
          <CardHeader className='pb-2'>
            <CardTitle className='text-base'>{copy.widgetService}</CardTitle>
            <CardDescription className='text-xs'>{serviceSummary}</CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div className='flex items-center gap-3'>
              {connected ? null : (
                <SmartLoader
                  loaderKey={uiStyle.loader}
                  dark={dark}
                  size={56}
                  label={copy.service}
                />
              )}
              <div className='min-w-0 flex-1'>
                <div className='text-xs font-medium break-all'>{state.service || copy.serviceDown}</div>
                <div className='ws-mono text-[11px] text-muted-foreground mt-0.5'>
                  {copy.privilegeLabel}: {state.privilege || copy.none}
                </div>
              </div>
            </div>
            <div className='grid grid-cols-2 gap-2'>
              <div className='ws-sub-pill p-2.5'>
                <span className='text-[10.5px] text-muted-foreground'>{zh ? '工作区位置' : 'Workspace Root'}</span>
                <strong className='ws-mono text-xs truncate' title={state.selectedRoot ?? ''}>{state.selectedRoot ?? copy.none}</strong>
              </div>
              <div className='ws-sub-pill p-2.5'>
                <span className='text-[10.5px] text-muted-foreground'>{zh ? '加密保险库' : 'Encrypted Vault'}</span>
                <strong className='text-xs'>
                  {!state.protection
                    ? copy.none
                    : state.protection.encrypted
                      ? state.protection.locked
                        ? copy.vaultLocked
                        : copy.vaultUnlocked
                      : copy.vaultUnencrypted}
                </strong>
              </div>
              <div className='ws-sub-pill p-2.5'>
                <span className='text-[10.5px] text-muted-foreground'>{zh ? '监控根目录 / 网卡' : 'Roots / NICs'}</span>
                <strong className='ws-num text-xs'>
                  {state.onboarding.scope.roots.length} {zh ? '目录' : 'roots'} · {state.onboarding.scope.interfaces.length} {zh ? '网卡' : 'NICs'}
                </strong>
              </div>
              <div className='ws-sub-pill p-2.5'>
                <span className='text-[10.5px] text-muted-foreground'>{zh ? '本地 MCP / 缺口数' : 'Local MCP / Gaps'}</span>
                <strong className='ws-num text-xs'>
                  {state.onboarding.localMcp ? (zh ? '已开启' : 'On') : (zh ? '关闭' : 'Off')} · {state.markers.length} {zh ? '条标记' : 'markers'}
                </strong>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card className={card.className} data-kind={card.kind}>
          <CardHeader className='pb-2'>
            <CardTitle className='text-base'>{copy.modeTitle}</CardTitle>
            <CardDescription className='text-xs'>
              {zh ? '控制实时采集、暂停、历史回放与完全停止；所有状态变更自动写入诚实缺口时间线' : 'Switch live, pause, history, or stop; all transitions emit honest gap markers'}
            </CardDescription>
          </CardHeader>
          <CardContent>
            <ModeControlPanel state={state} />
          </CardContent>
        </Card>
      </div>

      {/* Active Monitor Processes & Runtime Detail */}
      <Card className={card.className} data-kind={card.kind}>
        <CardHeader className='pb-2'>
          <div className='flex items-center justify-between gap-2'>
            <CardTitle className='text-base'>{zh ? '运行中采集器与宿主进程状态' : 'Active Collectors & Host Processes'}</CardTitle>
            <span className='ws-badge-blue'>{runningPlugins.length} / {state.plugins.length} {zh ? '运行中' : 'running'}</span>
          </div>
          <CardDescription className='text-xs'>
            {zh ? '实时展示已启动的原生采集插件 PID、权限授权与可用状态；关闭或停止监控时按序释放句柄' : 'Live native collector PIDs, granted permissions, and availability status'}
          </CardDescription>
        </CardHeader>
        <CardContent>
          {runningPlugins.length === 0 ? (
            <div className='ws-sub-pill p-3 text-xs text-muted-foreground'>
              {zh ? '当前无运行中的采集插件，可在上方点击“启动实时监控”或在插件市场启用采集器。' : 'No active collector plugins. Click Start Live above or enable monitors in Plugins.'}
            </div>
          ) : (
            <div className='grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4'>
              {runningPlugins.map((p) => (
                <div key={p.id} className='ws-sub-pill p-2.5 gap-1'>
                  <div className='flex items-center justify-between gap-2'>
                    <strong className='text-xs truncate'>{p.name}</strong>
                    <span className='ws-badge-green'>{p.phase}</span>
                  </div>
                  <div className='ws-mono text-[10.5px] text-muted-foreground'>
                    {p.id} · PID {p.pid ?? '—'}
                  </div>
                  <div className='text-[10.5px] text-muted-foreground'>
                    {zh ? '已授权' : 'Grants'}: {p.grants.length} · {p.availability}
                  </div>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </section>
  )
}

export function TrayReleaseControl({ showSettingsLink = false }: { showSettingsLink?: boolean }) {
  const state = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const activeLang = resolveLanguage(state.language, state.systemLocale)
  const trayCopy = trayReleaseCopyFor(state.language, state.systemLocale)
  const uiStyle = normalizeUiStyle(state.uiStyle)
  const card = cardSurface(state.theme, uiStyle)
  const [busy, setBusy] = useState(false)
  const [notice, setNotice] = useState<string | null>(null)

  const tray = state.trayRelease ?? null
  const supported = tray?.supported === true
  const activeDelay: TrayReleaseDelay = tray?.delaySecs ?? 300
  const webviewState = tray?.webviewState ?? 'unavailable'
  const releaseCount = tray?.releaseCount ?? 0
  const lastReleased = formatUnixMs(tray?.lastReleasedUnixMs, activeLang)

  const selectDelay = async (delaySecs: TrayReleaseDelay) => {
    if (busy || !supported) return
    setBusy(true)
    try {
      const result = await setTrayRelease(delaySecs)
      setNotice(commandMessage(result.error, copy))
      await refresh()
    } finally {
      setBusy(false)
    }
  }

  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardHeader>
        <CardTitle>{trayCopy.title}</CardTitle>
        <CardDescription>{trayCopy.description}</CardDescription>
        <CardAction>
          <div className='flex flex-wrap items-center gap-1.5'>
            <Badge
              variant={
                webviewState === 'attached'
                  ? 'default'
                  : webviewState === 'released'
                    ? 'secondary'
                    : 'outline'
              }
            >
              {trayCopy.states[webviewState]}
            </Badge>
            {tray && !tray.configured ? <Badge variant='outline'>{trayCopy.defaultBadge}</Badge> : null}
            {showSettingsLink ? (
              <Button type='button' size='sm' variant='outline' asChild>
                <Link to='/settings'>{trayCopy.openSettings}</Link>
              </Button>
            ) : null}
          </div>
        </CardAction>
      </CardHeader>
      <CardContent className='flex flex-col gap-3'>
        <div className='flex flex-col gap-1.5'>
          <span className='text-xs font-medium text-muted-foreground'>{trayCopy.delayLabel}</span>
          <div className='flex flex-wrap gap-2' role='group' aria-label={trayCopy.delayLabel}>
            {TRAY_RELEASE_DELAYS.map((secs) => (
              <Button
                key={secs}
                type='button'
                size='sm'
                variant={activeDelay === secs ? 'default' : 'outline'}
                aria-pressed={activeDelay === secs}
                disabled={busy || !supported}
                onClick={() => void selectDelay(secs)}
              >
                {trayCopy.delays[secs]}
              </Button>
            ))}
          </div>
        </div>
        <div className='grid grid-cols-1 gap-2 text-xs sm:grid-cols-3'>
          <div className='rounded-lg border border-border/60 p-2.5'>
            <div className='text-muted-foreground'>{trayCopy.stateLabel}</div>
            <div className='font-semibold mt-0.5'>{trayCopy.states[webviewState]}</div>
          </div>
          <div className='rounded-lg border border-border/60 p-2.5'>
            <div className='text-muted-foreground'>{trayCopy.releaseCountLabel}</div>
            <div className='ws-num font-semibold mt-0.5'>{releaseCount}</div>
          </div>
          <div className='rounded-lg border border-border/60 p-2.5'>
            <div className='text-muted-foreground'>{trayCopy.lastReleasedLabel}</div>
            <div className='ws-num font-semibold mt-0.5'>{lastReleased ?? trayCopy.neverReleased}</div>
          </div>
        </div>
        <p className='text-xs text-muted-foreground'>{trayCopy.backgroundNotice}</p>
        {tray && !tray.supported ? (
          <Alert>
            <AlertDescription>{trayCopy.unsupportedNotice}</AlertDescription>
          </Alert>
        ) : null}
        {notice ? <p role='alert' className='text-sm text-destructive'>{notice}</p> : null}
      </CardContent>
    </Card>
  )
}

export function SettingsPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const activeLang = resolveLanguage(state.language, state.systemLocale)
  const activeTheme = effectiveTheme(state.theme)
  const uiStyle = normalizeUiStyle(state.uiStyle)
  const card = cardSurface(state.theme, uiStyle)
  const dark = isDarkAppearance(state.theme, uiStyle)
  const { notice, setNotice, busy, run } = useCommandRunner()
  const vault = useCommandRunner()
  const [vaultPassword, setVaultPassword] = useState('')
  const [newVaultPassword, setNewVaultPassword] = useState('')
  const [autoLockInput, setAutoLockInput] = useState('0')
  const [retentionInput, setRetentionInput] = useState(
    state.onboarding.retentionDays === null ? '' : String(state.onboarding.retentionDays),
  )
  const [rootInput, setRootInput] = useState(state.selectedRoot ?? '')
  const layout = normalizeDashboard(state.dashboard)
  const isZh = activeLang === 'zh-CN'

  useEffect(() => {
    setRootInput(state.selectedRoot ?? '')
  }, [state.selectedRoot])

  useEffect(() => {
    setRetentionInput(state.onboarding.retentionDays === null ? '' : String(state.onboarding.retentionDays))
  }, [state.onboarding.retentionDays])

  const updateStyle = (patch: Partial<UiStyle>) => {
    void run({ command: 'set-ui-style', style: { ...uiStyle, ...patch } })
  }

  const saveRetention = () => {
    const value = retentionDays(retentionInput)
    if (value === undefined) {
      setNotice(copy.invalidDays)
      return
    }
    void run({ command: 'confirm-retention', days: value })
  }

  const enableVaultEncryption = () => {
    const seconds = wholeNumber(autoLockInput, 0, 604800)
    if (seconds === undefined) {
      setNotice(copy.invalidLock)
      return
    }
    void vault.run({ command: 'enable-encryption', password: newVaultPassword, autoLockSeconds: seconds }).then((res) => {
      if (res.ok) setNewVaultPassword('')
    })
  }

  const slotGroups: {
    key: 'titlebar' | 'sidebar' | 'whitePreset' | 'blackPreset' | 'glassPreset' | 'card' | 'table' | 'controls'
    label: string
    options: { id: string; text: string }[]
  }[] = [
    {
      key: 'titlebar',
      label: copy.styleTitlebarLabel,
      options: [
        { id: '1A', text: isZh ? '1A 一体化' : '1A Unified' },
        { id: '1B', text: isZh ? '1B 微标题条' : '1B Thin Strip' },
        { id: '1C', text: isZh ? '1C 悬浮胶囊' : '1C Capsule' },
      ],
    },
    {
      key: 'sidebar',
      label: copy.styleSidebarLabel,
      options: [
        { id: '2A', text: isZh ? '2A Inset 悬浮' : '2A Inset' },
        { id: '2B', text: isZh ? '2B 贴边通栏' : '2B Docked' },
        { id: '2C', text: isZh ? '2C 浮岛药丸' : '2C Pill Island' },
      ],
    },
    {
      key: 'whitePreset',
      label: copy.styleWhitePresetLabel,
      options: [
        { id: '3A', text: isZh ? '3A 漫反射' : '3A Soft Frosted' },
        { id: '3B', text: isZh ? '3B 冰瓷 Mica' : '3B Ice Mica' },
        { id: '3C', text: isZh ? '3C 通透彩玻' : '3C Clear Acrylic' },
      ],
    },
    {
      key: 'blackPreset',
      label: copy.styleBlackPresetLabel,
      options: [
        { id: '4A', text: isZh ? '4A 极光磨砂' : '4A Aurora Dark' },
        { id: '4B', text: isZh ? '4B 炭黑 Mica' : '4B Dark Mica' },
        { id: '4C', text: isZh ? '4C 曜石双高光' : '4C Obsidian Gloss' },
      ],
    },
    {
      key: 'glassPreset',
      label: copy.styleGlassPresetLabel,
      options: [
        { id: '5A', text: isZh ? '5A 晴空透镜' : '5A Light Lens' },
        { id: '5B', text: isZh ? '5B 暗夜棱镜' : '5B Dark Prism' },
        { id: '5C', text: isZh ? '5C 双态自适应' : '5C Adaptive' },
      ],
    },
    {
      key: 'card',
      label: copy.styleCardLabel,
      options: [
        { id: '6A', text: isZh ? '6A 柔和圆角' : '6A Soft Card' },
        { id: '6B', text: isZh ? '6B 紧凑色条' : '6B Accent Bar' },
        { id: '6C', text: isZh ? '6C 超椭圆浮雕' : '6C Glass Bevel' },
      ],
    },
    {
      key: 'table',
      label: copy.styleTableLabel,
      options: [
        { id: '7A', text: isZh ? '7A 细线清晰' : '7A Clean Lines' },
        { id: '7B', text: isZh ? '7B 斑马纹' : '7B Striped' },
        { id: '7C', text: isZh ? '7C 悬浮行卡' : '7C Row Cards' },
      ],
    },
    {
      key: 'controls',
      label: copy.styleControlsLabel,
      options: [
        { id: '8A', text: isZh ? '8A 均衡圆角' : '8A Balanced' },
        { id: '8B', text: isZh ? '8B 胶囊玻璃' : '8B Glass Pill' },
        { id: '8C', text: isZh ? '8C 紧凑硬朗' : '8C Crisp Compact' },
      ],
    },
  ]

  const entranceOptions: UiStyle['entrance'][] = [
    'fade-in', 'fade-up', 'fade-down', 'scale-in', 'slide-left', 'slide-right', 'zoom-in', 'none',
  ]

  const themes: { id: ThemeName; label: string; desc: string }[] = [
    { id: 'white-acrylic', label: copy.whiteAcrylic, desc: copy.whiteAcrylicDesc },
    { id: 'black-acrylic', label: copy.blackAcrylic, desc: copy.blackAcrylicDesc },
    { id: 'liquid-glass', label: copy.liquidGlass, desc: copy.liquidGlassDesc },
  ]

  return (
    <section className='flex flex-col gap-4'>
      <div className='ws-page-head glass ws-card-glass' data-kind={card.kind}>
        <div className='min-w-0'>
          <h1 className='text-lg font-bold tracking-tight'>{copy.settings}</h1>
          <p className='text-xs text-muted-foreground mt-0.5'>
            {state.theme ? copy.themeDefaultNotice : copy.themeUnset}
          </p>
        </div>
        <div className='flex min-w-0 flex-wrap gap-2'>
          <Button size='sm' variant='outline' asChild>
            <Link to='/settings/capture-policy'><SlidersHorizontal />{copy.capturePolicyNav}</Link>
          </Button>
          <Button size='sm' variant='outline' asChild>
            <Link to='/telemetry'>{activeLang === 'zh-CN' ? '采集与保存' : 'Collection and saving'}</Link>
          </Button>
          <Button size='sm' variant='outline' asChild>
            <Link to='/self-usage'><Activity />{copy.selfUsage}</Link>
          </Button>
        </div>
      </div>

      <Card className={card.className} data-kind={card.kind}>
        <CardHeader className='pb-2'>
          <CardTitle className='text-base'>{copy.theme}</CardTitle>
        </CardHeader>
        <CardContent className='grid grid-cols-1 gap-3 md:grid-cols-3'>
          {themes.map((item) => {
            const selected = activeTheme === item.id
            const lens = item.id === 'liquid-glass'
            return (
              <div
                key={item.id}
                className={`flex flex-col justify-between gap-3 rounded-xl border p-4 ${
                  selected ? 'border-primary ring-2 ring-primary/30' : 'border-border/70'
                }`}
              >
                <div className='flex flex-col gap-1'>
                  <div className='flex items-center justify-between gap-2'>
                    <span className='font-semibold text-sm'>{item.label}</span>
                    {selected ? <Badge>{isZh ? '当前生效' : 'Active'}</Badge> : null}
                  </div>
                  <p className='text-xs text-muted-foreground'>{item.desc}</p>
                </div>
                <Button
                  type='button'
                  size='sm'
                  variant={selected ? 'default' : 'outline'}
                  className={lens ? 'glass' : undefined}
                  data-kind={lens ? 'light' : undefined}
                  data-lens={lens ? '' : undefined}
                  onClick={() => void run({ command: 'set-theme', theme: item.id })}
                >
                  {item.label}
                </Button>
              </div>
            )
          })}
        </CardContent>
      </Card>

      <div className='ws-grid-2col items-start'>
        <Card className={card.className} data-kind={card.kind}>
          <CardHeader>
            <CardTitle>{copy.language}</CardTitle>
            <CardDescription>{copy.languageHelp}</CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div className='flex flex-wrap items-center gap-2'>
              <Button
                type='button'
                variant={activeLang === 'zh-CN' ? 'default' : 'outline'}
                onClick={() => void run({ command: 'set-language', language: 'zh-CN' })}
              >
                {copy.chinese}
              </Button>
              <Button
                type='button'
                variant={activeLang === 'en' ? 'default' : 'outline'}
                onClick={() => void run({ command: 'set-language', language: 'en' })}
              >
                {copy.english}
              </Button>
            </div>
            <div className='flex flex-wrap items-center gap-3'>
              <InkSwitch
                checked={activeLang === 'zh-CN'}
                dark={dark}
                label={`${copy.language}: ${activeLang === 'zh-CN' ? copy.chinese : copy.english}`}
                onChange={(on) =>
                  void run({ command: 'set-language', language: on ? 'zh-CN' : 'en' })
                }
              />
              <div className='text-xs text-muted-foreground'>
                <div>
                  {copy.language}: {activeLang === 'zh-CN' ? copy.chinese : copy.english}
                </div>
                {state.systemLocale ? (
                  <div>
                    {copy.systemLocaleLabel}: {state.systemLocale}
                    {state.language ? '' : ` · ${copy.languageAutoNote}`}
                  </div>
                ) : null}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card className={card.className} data-kind={card.kind}>
          <CardHeader>
            <CardTitle>{copy.close}</CardTitle>
          </CardHeader>
          <CardContent className='flex flex-wrap gap-2'>
            <Button
              type='button'
              variant={state.close === 'ask' || state.close === null ? 'default' : 'outline'}
              onClick={() => void run({ command: 'set-close', close: 'ask' })}
            >
              {copy.closeAsk}
            </Button>
            <Button
              type='button'
              variant={state.close === 'tray' ? 'default' : 'outline'}
              onClick={() => void run({ command: 'set-close', close: 'tray' })}
            >
              {copy.closeTray}
            </Button>
            <Button
              type='button'
              variant={state.close === 'exit' ? 'default' : 'outline'}
              onClick={() => void run({ command: 'set-close', close: 'exit' })}
            >
              {copy.closeExit}
            </Button>
          </CardContent>
        </Card>
      </div>

      <TrayReleaseControl />

      {/* Necessary System Behavior, Startup, Refresh, Retention & MCP Settings */}
      <div className='grid grid-cols-1 gap-4 lg:grid-cols-2'>
        <Card className={card.className} data-kind={card.kind}>
          <CardHeader>
            <CardTitle>{isZh ? '启动、本机 MCP 与界面刷新' : 'Startup, Local MCP & Refresh'}</CardTitle>
            <CardDescription>
              {isZh
                ? '开机自启、本机 MCP 授权开关、仪表盘自动刷新频率与排版密度。'
                : 'Boot behavior, local MCP authorization, dashboard refresh rate, and density.'}
            </CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-4'>
            <div className='flex items-center justify-between gap-3'>
              <div className='text-sm'>
                <div className='font-medium'>{copy.bootLabel}</div>
                <div className='text-xs text-muted-foreground'>
                  {isZh ? '默认关闭，按需开启随系统启动' : 'Off by default; opt in to start at login'}
                </div>
              </div>
              <SmartSwitch
                switchStyle={uiStyle.switchStyle}
                checked={state.settings.startAtLogin}
                dark={dark}
                label={copy.bootLabel}
                onChange={(enabled) => void run({ command: 'set-boot', startAtLogin: enabled })}
              />
            </div>
            <Separator />
            <div className='flex items-center justify-between gap-3'>
              <div className='text-sm'>
                <div className='font-medium'>{copy.mcpLabel}</div>
                <div className='text-xs text-muted-foreground'>
                  {isZh ? '仅本机认证连接，拒绝远程调用' : 'Local authenticated access only; remote calls denied'}
                </div>
              </div>
              <SmartSwitch
                switchStyle={uiStyle.switchStyle}
                checked={state.onboarding.mcp}
                dark={dark}
                label={copy.mcpLabel}
                onChange={(enabled) => void run({ command: 'set-mcp', enabled })}
              />
            </div>
            <Separator />
            <div className='grid grid-cols-1 gap-3 sm:grid-cols-2'>
              <div className='flex flex-col gap-1.5 text-sm'>
                <span className='font-medium'>{copy.dashboardRefresh}</span>
                <Select
                  value={String(layout.refreshMs)}
                  onValueChange={(value) =>
                    void run({
                      command: 'set-dashboard',
                      layout: { ...layout, refreshMs: Number(value) as DashboardLayout['refreshMs'] },
                    })
                  }
                >
                  <SelectTrigger size='sm'>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value='1000'>1s</SelectItem>
                    <SelectItem value='2000'>2s</SelectItem>
                    <SelectItem value='5000'>5s</SelectItem>
                    <SelectItem value='10000'>10s</SelectItem>
                    <SelectItem value='0'>{copy.dashboardManual}</SelectItem>
                  </SelectContent>
                </Select>
              </div>
              <div className='flex flex-col gap-1.5 text-sm'>
                <span className='font-medium'>{copy.dashboardDensity}</span>
                <Select
                  value={layout.density}
                  onValueChange={(value) =>
                    void run({
                      command: 'set-dashboard',
                      layout: { ...layout, density: value === 'compact' ? 'compact' : 'comfortable' },
                    })
                  }
                >
                  <SelectTrigger size='sm'>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value='comfortable'>{copy.dashboardComfortable}</SelectItem>
                    <SelectItem value='compact'>{copy.dashboardCompact}</SelectItem>
                  </SelectContent>
                </Select>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card className={card.className} data-kind={card.kind}>
          <CardHeader>
            <CardTitle>{isZh ? '工作区位置与数据留存策略' : 'Workspace Location & Retention'}</CardTitle>
            <CardDescription>
              {isZh
                ? '管理本机数据存储根目录（默认留存永久，绝不自动静默删除）。'
                : 'Configure local storage root and optional retention policy (indefinite by default).'}
            </CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-4'>
            <div className='flex flex-col gap-2'>
              <label className='flex flex-col gap-1 text-sm'>
                <span className='font-medium'>{copy.locationLabel}</span>
                <Input
                  className='ws-mono text-xs'
                  value={rootInput}
                  onChange={(e) => setRootInput(e.target.value)}
                  placeholder='D:\WinStrataData'
                />
              </label>
              <div className='flex flex-wrap gap-2'>
                <Button
                  type='button'
                  size='sm'
                  disabled={busy || !rootInput.trim()}
                  onClick={() => void run({ command: 'choose-location', root: rootInput.trim(), language: activeLang })}
                >
                  {copy.useLocation}
                </Button>
                <FolderButton onSelect={setRootInput} />
              </div>
            </div>
            <Separator />
            <div className='flex flex-col gap-2'>
              <label className='flex flex-col gap-1 text-sm'>
                <span className='font-medium'>{copy.retentionLabel}</span>
                <Input
                  inputMode='numeric'
                  value={retentionInput}
                  onChange={(e) => setRetentionInput(e.target.value)}
                  placeholder={isZh ? '留空表示永久留存' : 'Blank = indefinite'}
                />
              </label>
              <div className='flex items-center gap-2'>
                <Button type='button' size='sm' variant='outline' disabled={busy} onClick={saveRetention}>
                  {isZh ? '保存留存策略' : 'Save Retention'}
                </Button>
                <span className='text-xs text-muted-foreground'>
                  {state.onboarding.retentionDays === null
                    ? isZh ? '当前：永久留存' : 'Current: Indefinite'
                    : isZh ? `当前：${state.onboarding.retentionDays} 天` : `Current: ${state.onboarding.retentionDays} days`}
                </span>
              </div>
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Capture & Save Policy Entry */}
      <Card className={card.className} data-kind={card.kind}>
        <CardHeader>
          <CardTitle>{copy.capturePolicyTitle}</CardTitle>
          <CardDescription>{copy.capturePolicySubtitle}</CardDescription>
          <CardAction>
            <Button size='sm' variant='outline' asChild>
              <Link to='/settings/capture-policy'>
                <SlidersHorizontal className='size-3.5' />
                {copy.capturePolicyOpen}
              </Link>
            </Button>
          </CardAction>
        </CardHeader>
      </Card>

      {/* Encrypted Vault & Privacy Boundary */}
      <Card className={card.className} data-kind={card.kind}>
        <CardHeader>
          <CardTitle>{copy.vaultLabel}</CardTitle>
          <CardDescription>
            {isZh
              ? '所有采集数据、日志与密钥严格保留在本机；锁定时拒绝界面读取但实时提交不受中断。'
              : 'All telemetry, logs, and keys stay strictly local; locking blocks reads while live commits continue.'}
          </CardDescription>
          <CardAction>
            <Badge variant={state.protection?.locked ? 'destructive' : state.protection?.encrypted ? 'default' : 'secondary'}>
              {!state.protection
                ? copy.unobserved
                : state.protection.encrypted
                  ? state.protection.locked
                    ? copy.vaultLocked
                    : copy.vaultUnlocked
                  : copy.vaultUnencrypted}
            </Badge>
          </CardAction>
        </CardHeader>
        <CardContent className='flex flex-col gap-3'>
          {state.protection?.encrypted ? (
            <div className='flex flex-wrap items-end gap-3'>
              {state.protection.locked ? (
                <>
                  <label className='flex flex-col gap-1 text-sm'>
                    <Label>{copy.vaultPasswordPrompt}</Label>
                    <Input
                      type='password'
                      value={vaultPassword}
                      onChange={(event) => setVaultPassword(event.target.value)}
                    />
                  </label>
                  <Button
                    type='button'
                    disabled={vault.busy || !vaultPassword}
                    onClick={async () => {
                      const res = await vault.run({ command: 'vault-unlock', password: vaultPassword })
                      if (res.ok) setVaultPassword('')
                    }}
                  >
                    <Unlock className='size-4' />
                    {copy.vaultUnlockAction}
                  </Button>
                </>
              ) : (
                <Button
                  type='button'
                  variant='outline'
                  disabled={vault.busy}
                  onClick={() => void vault.run({ command: 'vault-lock' })}
                >
                  <Lock className='size-4' />
                  {copy.vaultLockAction}
                </Button>
              )}
            </div>
          ) : state.selectedRoot ? (
            <div className='flex flex-wrap items-end gap-3'>
              <label className='flex flex-col gap-1 text-sm'>
                <span className='font-medium'>{copy.encryptionPassword}</span>
                <Input
                  type='password'
                  value={newVaultPassword}
                  onChange={(e) => setNewVaultPassword(e.target.value)}
                  placeholder='8-1024 chars'
                />
              </label>
              <label className='flex flex-col gap-1 text-sm w-40'>
                <span className='font-medium'>{copy.autoLock}</span>
                <Input
                  inputMode='numeric'
                  value={autoLockInput}
                  onChange={(e) => setAutoLockInput(e.target.value)}
                />
              </label>
              <Button type='button' disabled={vault.busy || newVaultPassword.length < 8} onClick={enableVaultEncryption}>
                <Lock className='size-4' />
                {copy.encryptionLabel}
              </Button>
            </div>
          ) : (
            <p className='text-xs text-muted-foreground'>{copy.storageIdle}</p>
          )}
          {vault.notice ? <p role='alert' className='text-sm text-destructive'>{vault.notice}</p> : null}
        </CardContent>
      </Card>

      {state.selectedRoot && (state.onboarding.complete || ['retention', 'boot', 'encryption', 'mcp', 'baseline'].includes(state.onboarding.step)) ? (
        <Card className={card.className} data-kind={card.kind}>
          <CardContent className='pt-6'>
            <ScopeForm key={JSON.stringify(state.onboarding.scope)} copy={copy} scope={state.onboarding.scope} dark={dark} />
          </CardContent>
        </Card>
      ) : null}

      <Card className={card.className} data-kind={card.kind}>
        <CardHeader>
          <CardTitle>{copy.styleStudioTitle}</CardTitle>
          <CardDescription>{copy.styleStudioSubtitle}</CardDescription>
          <CardAction>
            <Button
              type='button'
              size='sm'
              variant='outline'
              onClick={() => void run({ command: 'reset-ui-style' })}
            >
              <RotateCcw className='size-3.5' />
              {copy.styleResetDefaults}
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent className='flex flex-col gap-5'>
          <div className='flex flex-wrap items-center justify-between gap-3 rounded-xl border border-border/60 p-3'>
            <span className='text-sm font-medium'>{copy.styleBackdropTitle}</span>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                size='sm'
                variant={uiStyle.backdrop === 'desktop' ? 'default' : 'outline'}
                onClick={() => updateStyle({ backdrop: 'desktop' })}
              >
                {copy.styleBackdropDesktop}
              </Button>
              <Button
                type='button'
                size='sm'
                variant={uiStyle.backdrop === 'aurora' ? 'default' : 'outline'}
                onClick={() => updateStyle({ backdrop: 'aurora' })}
              >
                {copy.styleBackdropAurora}
              </Button>
            </div>
          </div>

          <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
            {slotGroups.map((group) => (
              <div key={group.key} className='flex flex-col gap-2 rounded-xl border border-border/60 p-3'>
                <span className='text-xs font-semibold text-muted-foreground'>{group.label}</span>
                <div className='flex flex-wrap gap-1.5'>
                  {group.options.map((opt) => (
                    <Button
                      key={opt.id}
                      type='button'
                      size='sm'
                      variant={uiStyle[group.key] === opt.id ? 'default' : 'outline'}
                      onClick={() => updateStyle({ [group.key]: opt.id } as Partial<UiStyle>)}
                    >
                      {opt.text}
                    </Button>
                  ))}
                </div>
              </div>
            ))}
          </div>

          <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
            <div className='flex flex-col gap-2 rounded-xl border border-border/60 p-3'>
              <span className='text-xs font-semibold text-muted-foreground'>{copy.styleEntranceLabel}</span>
              <div className='flex flex-wrap gap-1.5'>
                {entranceOptions.map((item) => (
                  <Button
                    key={item}
                    type='button'
                    size='sm'
                    variant={uiStyle.entrance === item ? 'default' : 'outline'}
                    onClick={() => updateStyle({ entrance: item })}
                  >
                    {item}
                  </Button>
                ))}
              </div>
            </div>

            <div className='flex flex-col gap-3 rounded-xl border border-border/60 p-3'>
              <div className='flex flex-col gap-1.5'>
                <span className='text-xs font-semibold text-muted-foreground'>{copy.styleHoverLabel}</span>
                <div className='flex flex-wrap gap-1.5'>
                  {(['card-hover', 'tilt-card', 'none'] as const).map((item) => (
                    <Button
                      key={item}
                      type='button'
                      size='sm'
                      variant={uiStyle.hover === item ? 'default' : 'outline'}
                      onClick={() => updateStyle({ hover: item })}
                    >
                      {item}
                    </Button>
                  ))}
                </div>
              </div>
              <div className='flex flex-wrap gap-4'>
                <div className='flex flex-col gap-1.5'>
                  <span className='text-xs font-semibold text-muted-foreground'>{copy.styleSwitchLabel}</span>
                  <div className='flex gap-1.5'>
                    {(['ink-switch', 'switch'] as const).map((item) => (
                      <Button
                        key={item}
                        type='button'
                        size='sm'
                        variant={uiStyle.switchStyle === item ? 'default' : 'outline'}
                        onClick={() => updateStyle({ switchStyle: item })}
                      >
                        {item}
                      </Button>
                    ))}
                  </div>
                </div>
                <div className='flex flex-col gap-1.5'>
                  <span className='text-xs font-semibold text-muted-foreground'>{copy.styleConfirmLabel}</span>
                  <div className='flex gap-1.5'>
                    {(['dialog', 'hold-to-confirm'] as const).map((item) => (
                      <Button
                        key={item}
                        type='button'
                        size='sm'
                        variant={uiStyle.confirmStyle === item ? 'default' : 'outline'}
                        onClick={() => updateStyle({ confirmStyle: item })}
                      >
                        {item}
                      </Button>
                    ))}
                  </div>
                </div>
              </div>
            </div>
          </div>

          <div className='grid grid-cols-1 gap-3 md:grid-cols-3 rounded-xl border border-border/60 p-3'>
            <label className='flex flex-col gap-1 text-xs'>
              <span>{copy.styleRadiusLabel}: {uiStyle.radiusPx}px</span>
              <input
                type='range'
                min={8}
                max={22}
                value={uiStyle.radiusPx}
                onChange={(event) => updateStyle({ radiusPx: Number(event.target.value) })}
              />
            </label>
            <label className='flex flex-col gap-1 text-xs'>
              <span>{copy.styleBlurLabel}: {uiStyle.blurPx}px</span>
              <input
                type='range'
                min={6}
                max={32}
                value={uiStyle.blurPx}
                onChange={(event) => updateStyle({ blurPx: Number(event.target.value) })}
              />
            </label>
            <label className='flex flex-col gap-1 text-xs'>
              <span>{copy.styleOpacityLabel}: {uiStyle.opacityPct}%</span>
              <input
                type='range'
                min={38}
                max={88}
                value={uiStyle.opacityPct}
                onChange={(event) => updateStyle({ opacityPct: Number(event.target.value) })}
              />
            </label>
          </div>

          <div className='flex flex-col gap-2'>
            <span className='text-xs font-semibold text-muted-foreground'>{copy.styleLoaderLabel}</span>
            <div className='grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6'>
              {ALL_MOMENTS_LOADERS.map((item) => {
                const selected = uiStyle.loader === item.key
                return (
                  <button
                    key={item.key}
                    type='button'
                    onClick={() => updateStyle({ loader: item.key })}
                    className={`flex flex-col items-center gap-2 rounded-xl border p-2.5 text-center transition ${
                      selected
                        ? 'border-primary ring-2 ring-primary/30 bg-primary/10'
                        : 'border-border/60 hover:border-primary/40'
                    }`}
                  >
                    <MomentsLoader
                      loaderKey={item.key}
                      dark={dark}
                      size={28}
                      label={isZh ? item.nameZh : item.name}
                    />
                    <span className='text-xs font-medium leading-tight'>
                      {isZh ? item.nameZh : item.name}
                    </span>
                  </button>
                )
              })}
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Diagnostics & Data Export */}
      <Card className={card.className} data-kind={card.kind}>
        <CardHeader>
          <CardTitle>{isZh ? '诊断信息与状态导出' : 'Diagnostics & State Export'}</CardTitle>
          <CardDescription>
            {isZh
              ? '当前账户、权限级别、服务连接、启动性能实测及完整运行状态导出。'
              : 'Current user, privilege level, service status, startup measurements, and JSON export.'}
          </CardDescription>
        </CardHeader>
        <CardContent className='flex flex-col gap-3'>
          <div className='grid grid-cols-2 gap-3 text-xs sm:grid-cols-4'>
            <div className='rounded-lg border border-border/60 p-2.5'>
              <div className='text-muted-foreground'>{copy.user}</div>
              <div className='font-semibold mt-0.5'>{state.user || copy.none}</div>
            </div>
            <div className='rounded-lg border border-border/60 p-2.5'>
              <div className='text-muted-foreground'>{copy.privilegeLabel}</div>
              <div className='ws-mono font-semibold mt-0.5'>{state.privilege || copy.none}</div>
            </div>
            <div className='rounded-lg border border-border/60 p-2.5'>
              <div className='text-muted-foreground'>{copy.startupLatency}</div>
              <div className='ws-num font-semibold mt-0.5'>
                {state.startup?.elapsedUs != null ? `${(state.startup.elapsedUs / 1000).toFixed(1)} ms` : '—'}
              </div>
            </div>
            <div className='rounded-lg border border-border/60 p-2.5'>
              <div className='text-muted-foreground'>{copy.startupRss}</div>
              <div className='ws-num font-semibold mt-0.5'>
                {state.startup?.rssKiB != null ? formatBytes(state.startup.rssKiB * 1024) : '—'}
              </div>
            </div>
          </div>
          <div className='flex flex-wrap gap-2'>
            <Button
              type='button'
              variant='outline'
              size='sm'
              onClick={() =>
                downloadExport('winstrata-state.json', JSON.stringify(state, null, 2), 'application/json')
              }
            >
              <Download className='size-3.5' />
              {copy.dashboardExportJson}
            </Button>
            <Button
              type='button'
              variant='outline'
              size='sm'
              onClick={() => void run({ command: 'reset-dashboard' })}
            >
              <RotateCcw className='size-3.5' />
              {copy.dashboardReset}
            </Button>
            <Button
              type='button'
              variant='outline'
              size='sm'
              onClick={() => void run({ command: 'reset-ui-style' })}
            >
              <RotateCcw className='size-3.5' />
              {copy.styleResetDefaults}
            </Button>
          </div>
        </CardContent>
      </Card>
      {notice ? <p role='alert' className='text-sm text-destructive'>{notice}</p> : null}
    </section>
  )
}
