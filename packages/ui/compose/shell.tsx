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
  Languages,
  LayoutDashboard,
  Lock,
  Minus,
  Network,
  Palette,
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
  downloadExport,
  emptyState,
  fetchHostState,
  formatBytes,
  implemented,
  pluginChecked,
  pluginToggle,
  quickSteps,
  linesFromText,
  normalizeDashboard,
  normalizeUiStyle,
  postCommand,
  retentionDays,
  runningPhase,
  wholeNumber,
} from './api'
import { copyFor, resolveLanguage, type Copy, type Language } from './copy'
import { ALL_MOMENTS_LOADERS, InkSwitch, MomentsLoader, SignalReturn } from './moments'
import { HoverCardFrame, MotionEntrance, SmartLoader, SmartSwitch } from './slots'
import type { DashboardLayout, HostState, ScopeState, ThemeName, UiStyle } from './types'

export type { ThemeName } from './types'

const HostContext = createContext<{ state: HostState; refresh: () => Promise<void> }>({
  state: emptyState,
  refresh: async () => undefined,
})

export function useHost() {
  return useContext(HostContext).state
}

export function useRefreshState() {
  return useContext(HostContext).refresh
}

function effectiveTheme(theme: ThemeName | null): ThemeName {
  return theme ?? 'white-acrylic'
}

function commandMessage(error: string | null, copy: Copy) {
  switch (error) {
    case 'host_unavailable': return copy.stateFailed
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
        setNotice(commandMessage(result.error, copy))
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

function cardSurface(theme: ThemeName | null, uiStyle?: UiStyle) {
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

function OfficialSidebar({
  copy,
  user,
  theme,
  uiStyle,
}: {
  copy: Copy
  user: string
  theme: ThemeName | null
  uiStyle: UiStyle
}) {
  const { collapsible } = useLayout()
  const variant = uiStyle.sidebar === '2B' ? 'sidebar' : 'inset'
  const glass = glassSurface(theme, uiStyle)
  const initials = (user || 'WS').slice(0, 2).toUpperCase()
  return (
    <Sidebar
      collapsible={collapsible}
      variant={variant}
      className={glass.className}
      data-kind={glass.kind}
    >
      <SidebarHeader>
        <AppTitle title={copy.product} subtitle={copy.subtitle} />
      </SidebarHeader>
      <SidebarContent>
        <NavGroup
          title={copy.groupWorkspace}
          items={[
            { title: copy.overview, url: '/', icon: LayoutDashboard },
            { title: copy.plugins, url: '/plugins', icon: Blocks },
          ]}
        />
        <NavGroup
          title={copy.groupMonitoring}
          items={[
            { title: copy.activityNav, url: '/activity', icon: Cpu },
            { title: copy.telemetryNav, url: '/telemetry', icon: Activity },
            { title: copy.networkNav, url: '/network', icon: Network },
            { title: copy.disksNav, url: '/disks', icon: HardDrive },
          ]}
        />
        <NavGroup
          title={copy.groupWorkbench}
          items={[
            { title: copy.filters, url: '/filters', icon: Filter },
            { title: copy.tags, url: '/tags', icon: Tags },
            { title: copy.scripts, url: '/scripts', icon: SquareTerminal },
            { title: copy.storageNav, url: '/storage', icon: SlidersHorizontal },
          ]}
        />
        <NavGroup
          title={copy.groupSystem}
          items={[
            { title: copy.service, url: '/service', icon: Server },
            { title: copy.settings, url: '/settings', icon: Settings },
          ]}
        />
      </SidebarContent>
      <SidebarFooter>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton size='lg' asChild>
              <Link to='/settings'>
                <Avatar className='size-8 rounded-lg shrink-0'>
                  <AvatarFallback className='rounded-lg text-xs font-semibold'>{initials}</AvatarFallback>
                </Avatar>
                <div className='grid flex-1 text-start text-sm leading-tight' data-ws-sb-text=''>
                  <span className='truncate font-semibold'>{user || copy.user}</span>
                  <span className='truncate text-xs text-muted-foreground'>{copy.officialGui}</span>
                </div>
              </Link>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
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
  const pathname = useRouterState({ select: (s) => s.location.pathname })
  const activeLang = resolveLanguage(state.language, state.systemLocale)
  const copy = copyFor(state.language, state.systemLocale)
  const activeTheme = effectiveTheme(state.theme)
  const uiStyle = useMemo(() => normalizeUiStyle(state.uiStyle), [state.uiStyle])
  const dark = isDarkAppearance(state.theme, uiStyle)
  const glass = glassSurface(state.theme, uiStyle)
  const refreshMs = normalizeDashboard(state.dashboard).refreshMs

  const [unavailable, setUnavailable] = useState(false)
  const request = useRef(0)
  const applied = useRef(0)
  const previous = useRef<string | null>(null)
  const refresh = useCallback(async () => {
    const id = ++request.current
    const next = await fetchHostState().catch(() => null)
    // 忽略晚到的旧状态，避免锁定或保存后又显示旧数据。
    if (id < applied.current) return
    applied.current = id
    setUnavailable(!next || next.run === 'not_observed')
    // 常见的空闲响应完全相同。仅缓存较小的比较值，避免重复渲染或常驻大段历史。
    const snapshot = next ? JSON.stringify(next) : null
    if (next && snapshot !== previous.current) setState(next)
    previous.current = snapshot && snapshot.length <= 65536 ? snapshot : null
  }, [])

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
    const lenses = Array.from(document.querySelectorAll<HTMLElement>('[data-lens]'))
    const mounted =
      activeTheme === 'liquid-glass' || uiStyle.controls === '8B'
        ? lenses.map((node) => liquidGlass(node))
        : []
    return () => {
      for (const item of mounted) item.destroy()
    }
  }, [activeTheme, activeLang, dark, pathname, state.nativeChrome, uiStyle])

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

  const pageLabel = useMemo(() => {
    switch (pathname) {
      case '/':
        return copy.overview
      case '/plugins':
        return copy.plugins
      case '/activity':
        return copy.activityNav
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
      case '/settings':
        return copy.settings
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
    <div className='ws-no-drag ws-window-controls ms-1 inline-flex items-center gap-0.5'>
      <Button
        type='button'
        size='icon-sm'
        variant='ghost'
        aria-label={copy.winMinimize}
        onClick={() => void postCommand({ command: 'window-minimize' })}
      >
        <Minus className='size-3.5' />
      </Button>
      <Button
        type='button'
        size='icon-sm'
        variant='ghost'
        aria-label={copy.winMaximize}
        onClick={() => void postCommand({ command: 'window-toggle-maximize' })}
      >
        <Square className='size-3' />
      </Button>
      <Button
        type='button'
        size='icon-sm'
        variant='ghost'
        className='hover:bg-destructive hover:text-destructive-foreground'
        aria-label={copy.winClose}
        onClick={async () => {
          await postCommand({ command: 'window-close-click' })
          await refresh()
        }}
      >
        <X className='size-3.5' />
      </Button>
    </div>
  ) : null

  return (
    <HostContext.Provider value={{ state, refresh }}>
      <div aria-hidden='true' className='ws-backdrop' />
      <AuthenticatedLayout
        skipLabel={copy.skip}
        sidebar={<OfficialSidebar copy={copy} user={state.user} theme={state.theme} uiStyle={uiStyle} />}
      >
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
        <Header
          fixed
          className={`${glass.className} ws-header-chrome border-b border-border/50`}
          data-kind={glass.kind}
          onMouseDown={onDragMouseDown}
          onDoubleClick={(event) => {
            if (!state.nativeChrome) return
            const target = event.target as HTMLElement | null
            if (target?.closest('button, a, input, [role="button"]')) return
            void postCommand({ command: 'window-toggle-maximize' })
          }}
        >
          <div className='flex min-w-0 items-center gap-2'>
            <span className='truncate text-sm font-semibold'>{pageLabel}</span>
            <Badge variant={state.run === 'live' && !state.paused ? 'default' : 'secondary'}>
              {runBadge}
            </Badge>
          </div>
          <div className='ws-no-drag ws-header-actions ms-auto flex shrink-0 items-center gap-1.5'>
            <Button
              type='button'
              size='sm'
              variant='outline'
              className='hidden sm:inline-flex gap-1.5'
              onClick={() => setCommandOpen(true)}
            >
              <Search className='size-3.5' />
              <span>{copy.commandSearch}</span>
            </Button>
            <div className='ws-header-language inline-flex items-center rounded-md border border-input bg-background/50 p-0.5'>
              <Button
                type='button'
                size='sm'
                variant={activeLang === 'zh-CN' ? 'default' : 'ghost'}
                className='h-7 px-2 text-xs'
                onClick={() => void switchLanguage('zh-CN')}
                aria-label='切换到简体中文'
              >
                中文
              </Button>
              <Button
                type='button'
                size='sm'
                variant={activeLang === 'en' ? 'default' : 'ghost'}
                className='h-7 px-2 text-xs'
                onClick={() => void switchLanguage('en')}
                aria-label='Switch to English'
              >
                EN
              </Button>
            </div>
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button
                  type='button'
                  size='sm'
                  variant='outline'
                  className={activeTheme === 'liquid-glass' ? 'glass' : undefined}
                  data-kind={glass.kind}
                  data-lens={activeTheme === 'liquid-glass' ? '' : undefined}
                >
                  <Palette className='size-3.5' />
                  <span className='hidden md:inline'>
                    {activeTheme === 'white-acrylic'
                      ? copy.whiteAcrylic
                      : activeTheme === 'black-acrylic'
                        ? copy.blackAcrylic
                        : copy.liquidGlass}
                  </span>
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align='end'>
                <DropdownMenuItem onClick={() => void switchTheme('white-acrylic')}>
                  {copy.whiteAcrylic}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => void switchTheme('black-acrylic')}>
                  {copy.blackAcrylic}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => void switchTheme('liquid-glass')}>
                  {copy.liquidGlass}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
            {uiStyle.titlebar !== '1B' ? windowControls : null}
          </div>
        </Header>
        <Main fixed id='content' className='ws-main-glass overflow-y-auto'>
          <FadeIn>
            {state.closePending ? (
              <Alert className='mb-4'>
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
          </FadeIn>
          <MotionEntrance key={pathname} entrance={uiStyle.entrance}>
            {unavailable ? (
              <Alert variant='destructive'>
                <AlertDescription>
                  {state.storage === 'unavailable: session_busy' ? copy.sessionBusy : copy.stateFailed}
                  <Button variant='outline' size='sm' onClick={() => void refresh()}>{copy.refresh}</Button>
                </AlertDescription>
              </Alert>
            ) : <Outlet />}
          </MotionEntrance>
        </Main>
      </AuthenticatedLayout>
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

function OnboardingPanel({ state }: { state: HostState }) {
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
  const [dragId, setDragId] = useState<string | null>(null)
  const layout = normalizeDashboard(state.dashboard)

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

  return (
    <section className='flex flex-col gap-4'>
      <div className='flex flex-wrap items-start justify-between gap-3'>
        <div>
          <h1 className='text-2xl font-semibold tracking-tight'>{copy.dashboardTitle}</h1>
          <p className='text-sm text-muted-foreground'>{copy.dashboardSubtitle}</p>
        </div>
        <div className='flex flex-wrap items-center gap-2'>
          <Button type='button' size='sm' variant='outline' onClick={() => void refresh()}>
            <RefreshCw className='size-3.5' />
            {copy.refresh}
          </Button>
          <Button
            type='button'
            size='sm'
            variant='outline'
            onClick={() =>
              downloadExport(
                'winstrata-state.json',
                JSON.stringify(state, null, 2),
                'application/json',
              )
            }
          >
            <Download className='size-3.5' />
            {copy.dashboardExportJson}
          </Button>
          <Button
            type='button'
            size='sm'
            variant={editing ? 'default' : 'outline'}
            onClick={() => setEditing((prev) => !prev)}
          >
            <SlidersHorizontal className='size-3.5' />
            {editing ? copy.dashboardDone : copy.dashboardCustomize}
          </Button>
        </div>
      </div>

      {editing ? (
        <Card className={card.className} data-kind={card.kind}>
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

      {state.onboarding.complete ? null : <OnboardingPanel key={state.onboarding.step} state={state} />}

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
                        {state.service.startsWith('connected') ? null : styleObj.loader === 'signal-return' ? (
                          <SignalReturn dark={darkMode} label={copy.service} />
                        ) : (
                          <SmartLoader loaderKey={styleObj.loader} dark={darkMode} size={72} label={copy.service} />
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

export function PluginsPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const { notice, run, busy } = useCommandRunner()
  const card = cardSurface(state.theme)
  const dark = effectiveTheme(state.theme) === 'black-acrylic'
  const [search, setSearch] = useState('')
  const [tab, setTab] = useState('all')

  const batch = useMemo(
    () => state.plugins.filter((plugin) => plugin.id !== 'strata.rescue'),
    [state.plugins],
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

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.plugins}</h1>
        <p className='text-sm text-muted-foreground'>{copy.pluginsSwitch}</p>
        {state.protection?.locked ? <Link to='/settings' className='text-sm underline'>{copy.unlockFirst}</Link> : null}
        {notice ? <p role='alert' className='text-sm text-destructive'>{notice}</p> : null}
      </div>

      <Card className={card.className} data-kind={card.kind}>
        <CardContent className='flex flex-col gap-4 pt-6'>
          <div className='flex flex-wrap items-center justify-between gap-3'>
            <Input
              className='max-w-sm'
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              placeholder={copy.pluginsSearch}
            />
            <Tabs value={tab} onValueChange={setTab}>
              <TabsList>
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
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{copy.pluginsColOptIn}</TableHead>
                  <TableHead>{copy.pluginsColName}</TableHead>
                  <TableHead>{copy.pluginsColId}</TableHead>
                  <TableHead>{copy.pluginsColPlan}</TableHead>
                  <TableHead>{copy.pluginsColState}</TableHead>
                  <TableHead>{copy.pluginsColPhase}</TableHead>
                  <TableHead>{copy.pluginsColGrants}</TableHead>
                  <TableHead>{copy.pluginsColPage}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {filtered.map((plugin) => {
                  const optedIn = pluginChecked(state, plugin)
                  const route = pluginRoute(plugin.id)
                  const action = pluginToggle(state, plugin)
                  return (
                    <TableRow key={plugin.id}>
                      <TableCell>
                        <Checkbox
                          aria-label={plugin.name}
                          disabled={busy || !state.onboarding.complete || !state.protection || state.protection.locked ||
                            (action !== 'enable' && action !== 'disable')}
                          checked={optedIn}
                          onCheckedChange={(checked) => {
                            const ids = checked === true
                              ? [
                                  ...state.onboarding.optedIn.filter(
                                    (id) => id !== 'strata.rescue' && id !== plugin.id,
                                  ),
                                  plugin.id,
                                ]
                              : state.onboarding.optedIn.filter(
                                  (id) => id !== plugin.id && id !== 'strata.rescue',
                                )
                            void run({ command: 'opt-in', ids, changed: plugin.id })
                          }}
                        />
                      </TableCell>
                      <TableCell className='font-medium'>
                        <div className='flex flex-col items-start gap-1'>
                          <span>{plugin.name}</span>
                          {action === 'scope' ? (
                            <Link className='text-xs underline' to='/settings'>{copy.pluginsScope}</Link>
                          ) : action === 'pending' || action === 'unavailable' ? (
                            <span className='text-xs text-muted-foreground'>
                              {action === 'pending' ? `${copy.pluginNeeded} · ${plugin.pending.join(', ')}`
                                : plugin.availability === 'implementation_absent' ? copy.setupLater : copy.pluginUnavailable}
                            </span>
                          ) : null}
                        </div>
                      </TableCell>
                      <TableCell className='ws-mono text-xs'>{plugin.id}</TableCell>
                      <TableCell className='ws-mono text-xs'>{plugin.plan || '-'}</TableCell>
                      <TableCell>
                        <Badge
                          variant={
                            plugin.availability === 'implementation_absent'
                              ? 'outline'
                              : plugin.availability === 'ready'
                                ? 'default'
                                : 'secondary'
                          }
                        >
                          {plugin.availability}
                        </Badge>
                      </TableCell>
                      <TableCell className='ws-mono text-xs'>
                        {state.supportedMonitors.includes(plugin.id) ? <span className='block'>{plugin.enabled ? copy.pluginsActive : copy.pluginsOff}</span> : null}
                        {plugin.phase}
                        {plugin.pid ? ` (${plugin.pid})` : ''}
                      </TableCell>
                      <TableCell className='ws-mono text-xs'>
                        {plugin.grants.length}/{plugin.grants.length + plugin.pending.length}
                      </TableCell>
                      <TableCell>
                        {route ? (
                          <Button type='button' size='sm' variant='outline' asChild>
                            <Link to={route}>{copy.pluginsOpenPage}</Link>
                          </Button>
                        ) : (
                          <span className='text-xs text-muted-foreground'>-</span>
                        )}
                      </TableCell>
                    </TableRow>
                  )
                })}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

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
            onChange={(enabled) => void run({ command: 'set-rescue', enabled })}
          />
        </AlertDescription>
      </Alert>
    </section>
  )
}

export function ServicePage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const uiStyle = normalizeUiStyle(state.uiStyle)
  const card = cardSurface(state.theme, uiStyle)
  const dark = isDarkAppearance(state.theme, uiStyle)
  const connected = state.service.startsWith('connected')

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.service}</h1>
        <p className='text-sm text-muted-foreground'>{copy.honestStateNote}</p>
      </div>
      <div className='grid grid-cols-1 gap-4 lg:grid-cols-2'>
        <Card className={card.className} data-kind={card.kind}>
          <CardHeader>
            <CardTitle>{copy.widgetService}</CardTitle>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div className='flex items-center gap-3'>
              {connected ? null : (
                <SmartLoader
                  loaderKey={uiStyle.loader}
                  dark={dark}
                  size={72}
                  label={copy.service}
                />
              )}
              <div className='min-w-0'>
                <div className='font-medium'>{state.service || copy.serviceDown}</div>
                <div className='ws-mono text-xs text-muted-foreground'>
                  {copy.privilegeLabel}: {state.privilege || copy.none}
                </div>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card className={card.className} data-kind={card.kind}>
          <CardHeader>
            <CardTitle>{copy.modeTitle}</CardTitle>
          </CardHeader>
          <CardContent>
            <ModeControlPanel state={state} />
          </CardContent>
        </Card>
      </div>
    </section>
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
  const { notice, run } = useCommandRunner()
  const vault = useCommandRunner()
  const [vaultPassword, setVaultPassword] = useState('')
  const isZh = activeLang === 'zh-CN'

  const updateStyle = (patch: Partial<UiStyle>) => {
    void run({ command: 'set-ui-style', style: { ...uiStyle, ...patch } })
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
      <div>
        <h1 className='text-2xl font-semibold'>{copy.settings}</h1>
        <p className='text-sm text-muted-foreground'>
          {state.theme ? copy.themeDefaultNotice : copy.themeUnset}
        </p>
      </div>

      <Card className={card.className} data-kind={card.kind}>
        <CardHeader>
          <CardTitle>{copy.theme}</CardTitle>
          <CardDescription>{copy.themeDefaultNotice}</CardDescription>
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
                    {selected ? <Badge>{copy.yes}</Badge> : null}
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

      <div className='grid grid-cols-1 gap-4 lg:grid-cols-2'>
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

      {state.protection?.encrypted ? (
        <Card className={card.className} data-kind={card.kind}>
          <CardHeader>
            <CardTitle>{copy.vaultLabel}</CardTitle>
            <CardAction>
              <Badge variant={state.protection.locked ? 'destructive' : 'default'}>
                {state.protection.locked ? copy.vaultLocked : copy.vaultUnlocked}
              </Badge>
            </CardAction>
          </CardHeader>
          <CardContent className='flex flex-wrap items-end gap-3'>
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
              <Button type='button' variant='outline' disabled={vault.busy} onClick={() => void vault.run({ command: 'vault-lock' })}>
                <Lock className='size-4' />
                {copy.vaultLockAction}
              </Button>
            )}
            {vault.notice ? <p role='alert' className='text-sm text-destructive'>{vault.notice}</p> : null}
          </CardContent>
        </Card>
      ) : null}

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

      <div className='flex flex-wrap gap-2'>
        <Button
          type='button'
          variant='outline'
          onClick={() => void run({ command: 'reset-dashboard' })}
        >
          <RotateCcw className='size-3.5' />
          {copy.dashboardReset}
        </Button>
      </div>
      {notice ? <p role='alert' className='text-sm text-destructive'>{notice}</p> : null}
    </section>
  )
}
