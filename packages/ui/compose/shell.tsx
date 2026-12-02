import { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react'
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
  Network,
  Palette,
  RefreshCw,
  RotateCcw,
  Search,
  Server,
  Settings,
  ShieldAlert,
  SlidersHorizontal,
  SquareTerminal,
  Tags,
  Unlock,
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
  downloadExport,
  emptyState,
  fetchHostState,
  formatBytes,
  linesFromText,
  normalizeDashboard,
  postCommand,
} from './api'
import { copyFor, resolveLanguage, type Copy, type Language } from './copy'
import { InkSwitch, SignalReturn } from './moments'
import type { DashboardLayout, HostState, ScopeState, ThemeName } from './types'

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

function useCommandRunner() {
  const refresh = useRefreshState()
  const [notice, setNotice] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  const run = useCallback(
    async (body: Record<string, unknown>) => {
      setBusy(true)
      try {
        const result = await postCommand(body)
        setNotice(result.error)
        await refresh()
        return result
      } finally {
        setBusy(false)
      }
    },
    [refresh],
  )

  return { notice, setNotice, busy, run }
}

function glassSurface(theme: ThemeName | null) {
  const active = effectiveTheme(theme)
  const dark = active === 'black-acrylic'
  return {
    className: 'glass ws-shell-glass',
    kind: dark ? 'dark' : 'light',
  }
}

function cardSurface(theme: ThemeName | null) {
  const active = effectiveTheme(theme)
  const dark = active === 'black-acrylic'
  return {
    className: 'glass ws-card-glass',
    kind: dark ? 'dark' : 'light',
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
}: {
  copy: Copy
  user: string
  theme: ThemeName | null
}) {
  const { collapsible, variant } = useLayout()
  const glass = glassSurface(theme)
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
                <Avatar className='size-8 rounded-lg'>
                  <AvatarFallback className='rounded-lg text-xs font-semibold'>{initials}</AvatarFallback>
                </Avatar>
                <div className='grid flex-1 text-start text-sm leading-tight'>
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
  const glass = glassSurface(state.theme)
  const refreshMs = normalizeDashboard(state.dashboard).refreshMs

  const refresh = useCallback(async () => {
    const next = await fetchHostState().catch(() => null)
    if (next) setState(next)
  }, [])

  useEffect(() => {
    let stop = false
    const pull = async () => {
      const next = await fetchHostState().catch(() => null)
      if (!stop && next) setState(next)
    }
    void pull()
    if (refreshMs === 0) {
      return () => {
        stop = true
      }
    }
    const timer = window.setInterval(() => {
      void pull()
    }, refreshMs)
    return () => {
      stop = true
      window.clearInterval(timer)
    }
  }, [refreshMs])

  useEffect(() => {
    const root = document.documentElement
    root.classList.remove('dark')
    if (activeTheme === 'black-acrylic') root.classList.add('dark')
    root.dataset.theme = activeTheme
    root.lang = activeLang
    const lenses = Array.from(document.querySelectorAll<HTMLElement>('[data-lens]'))
    const mounted = activeTheme === 'liquid-glass' ? lenses.map((node) => liquidGlass(node)) : []
    return () => {
      for (const item of mounted) item.destroy()
    }
  }, [activeTheme, activeLang, pathname])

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

  return (
    <HostContext.Provider value={{ state, refresh }}>
      <div aria-hidden='true' className='ws-backdrop' />
      <AuthenticatedLayout
        skipLabel={copy.skip}
        sidebar={<OfficialSidebar copy={copy} user={state.user} theme={state.theme} />}
      >
        <Header fixed className={`${glass.className} border-b border-border/50`} data-kind={glass.kind}>
          <div className='flex min-w-0 items-center gap-2'>
            <span className='truncate text-sm font-semibold'>{pageLabel}</span>
            <Badge variant={state.run === 'live' && !state.paused ? 'default' : 'secondary'}>
              {runBadge}
            </Badge>
          </div>
          <div className='ms-auto flex flex-wrap items-center gap-1.5'>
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
            <div className='inline-flex items-center rounded-md border border-input bg-background/50 p-0.5'>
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
            <Outlet />
          </FadeIn>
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

function ScopeForm({ copy, scope, dark }: { copy: Copy; scope: ScopeState; dark: boolean }) {
  const { notice, busy, run } = useCommandRunner()
  const [roots, setRoots] = useState(scope.roots.join('\n'))
  const [types, setTypes] = useState(scope.fileTypes.join('\n'))
  const [processes, setProcesses] = useState(scope.processes.join('\n'))
  const [software, setSoftware] = useState(scope.software.join('\n'))
  const [registry, setRegistry] = useState(scope.registry.join('\n'))
  const [interfaces, setInterfaces] = useState(scope.interfaces.join('\n'))
  const [watch, setWatch] = useState(scope.watchProcesses)

  useEffect(() => {
    setRoots(scope.roots.join('\n'))
    setTypes(scope.fileTypes.join('\n'))
    setProcesses(scope.processes.join('\n'))
    setSoftware(scope.software.join('\n'))
    setRegistry(scope.registry.join('\n'))
    setInterfaces(scope.interfaces.join('\n'))
    setWatch(scope.watchProcesses)
  }, [scope])

  return (
    <div className='flex flex-col gap-3'>
      <div>
        <h3 className='text-base font-semibold'>{copy.scopeTitle}</h3>
        <p className='text-sm text-muted-foreground'>{copy.scopeBody}</p>
      </div>
      <div className='grid grid-cols-1 gap-3 md:grid-cols-2'>
        <label className='flex flex-col gap-1.5 text-sm'>
          <span className='font-medium'>{copy.rootsLabel}</span>
          <Textarea className='ws-mono min-h-20' value={roots} onChange={(e) => setRoots(e.target.value)} />
        </label>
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
              fileTypes: linesFromText(types),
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
      {notice ? <p className='text-sm text-destructive'>{notice}</p> : null}
    </div>
  )
}

function OnboardingPanel({ state }: { state: HostState }) {
  const activeLang = resolveLanguage(state.language, state.systemLocale)
  const copy = copyFor(state.language, state.systemLocale)
  const { notice, busy, run } = useCommandRunner()
  const [selectedLang, setSelectedLang] = useState<Language>(activeLang)
  const [root, setRoot] = useState(state.selectedRoot ?? '')
  const [days, setDays] = useState('')
  const [boot, setBoot] = useState(state.settings.startAtLogin)
  const [password, setPassword] = useState('')
  const [lock, setLock] = useState('0')
  const [mcp, setMcp] = useState(state.onboarding.mcp)
  const [chosen, setChosen] = useState<string[]>(state.onboarding.optedIn)
  const card = cardSurface(state.theme)
  const step = state.onboarding.step
  const dark = effectiveTheme(state.theme) === 'black-acrylic'

  useEffect(() => {
    setSelectedLang(activeLang)
  }, [activeLang])

  const steps = ['language', 'plugins', 'scope', 'retention', 'boot', 'encryption', 'mcp', 'baseline']
  const stepIdx = Math.max(0, steps.indexOf(step))

  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardHeader>
        <div className='flex flex-wrap items-center justify-between gap-2'>
          <div>
            <CardTitle>{copy.onboardingTitle}</CardTitle>
            <CardDescription>{copy.onboardingBody}</CardDescription>
          </div>
          <Badge variant='outline'>
            {copy.onboardingProgress}: {stepIdx + 1} / {steps.length} ({step})
          </Badge>
        </div>
      </CardHeader>
      <CardContent className='flex flex-col gap-4'>
        {step === 'language' ? (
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
                          {plugin.id} · {plugin.availability}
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
                {copy.plugins}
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

        {step === 'scope' ? <ScopeForm copy={copy} scope={state.onboarding.scope} dark={dark} /> : null}

        {step === 'retention' ? (
          <div className='flex flex-col gap-3'>
            <p className='text-sm text-muted-foreground'>{copy.retentionBody}</p>
            <label className='flex flex-col gap-1.5 text-sm max-w-xs'>
              <span className='font-medium'>{copy.retentionLabel}</span>
              <Input value={days} onChange={(event) => setDays(event.target.value)} />
            </label>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={() =>
                  void run({
                    command: 'confirm-retention',
                    days: days.trim() === '' ? null : Number(days),
                  })
                }
              >
                {copy.retentionLabel}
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
                {copy.bootLabel}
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
            <p className='text-sm text-muted-foreground'>{copy.encryptionBody}</p>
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
                <Input value={lock} onChange={(event) => setLock(event.target.value)} />
              </label>
            </div>
            <div className='flex flex-wrap gap-2'>
              <Button
                type='button'
                disabled={busy}
                onClick={() =>
                  void run({
                    command: 'enable-encryption',
                    password,
                    autoLockSeconds: Number(lock),
                  })
                }
              >
                {copy.encryptionLabel}
              </Button>
              <Button
                type='button'
                variant='outline'
                disabled={busy}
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
                {copy.mcpLabel}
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

        {notice ? <p className='text-sm text-destructive'>{notice}</p> : null}
      </CardContent>
    </Card>
  )
}

function ModeControlPanel({ state }: { state: HostState }) {
  const copy = copyFor(state.language, state.systemLocale)
  const { notice, busy, run } = useCommandRunner()
  return (
    <div className='flex flex-col gap-3'>
      <p className='text-sm text-muted-foreground'>{copy.modeBody}</p>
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
        <Button type='button' size='sm' disabled={busy} onClick={() => void run({ command: 'start-live' })}>
          {copy.live}
        </Button>
        <Button type='button' size='sm' variant='outline' disabled={busy} onClick={() => void run({ command: 'pause' })}>
          {copy.pause}
        </Button>
        <Button type='button' size='sm' variant='outline' disabled={busy} onClick={() => void run({ command: 'resume' })}>
          {copy.resume}
        </Button>
        <Button type='button' size='sm' variant='outline' disabled={busy} onClick={() => void run({ command: 'enter-history' })}>
          {copy.history}
        </Button>
        <Button type='button' size='sm' variant='destructive' disabled={busy} onClick={() => void run({ command: 'stop' })}>
          {copy.stopCollection}
        </Button>
      </div>
      <p className='text-xs text-muted-foreground'>{copy.noLossButton}</p>
      {state.markersNote ? <p className='text-xs text-destructive'>{state.markersNote}</p> : null}
      {state.markers.length === 0 ? (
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
      {notice ? <p className='text-sm text-destructive'>{notice}</p> : null}
    </div>
  )
}

export function OverviewPage() {
  const state = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const card = cardSurface(state.theme)
  const located = state.settings.monitoredRoots.length > 0 || state.onboarding.complete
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
    const ready = state.plugins.filter(
      (p) => p.availability === 'ready' || p.availability === 'running' || p.availability === 'paused',
    ).length
    const running = state.plugins.filter(
      (p) => p.phase === 'running' || p.phase === 'paused',
    ).length
    const absent = state.plugins.filter((p) => p.availability === 'implementation_absent').length
    const unobserved = Math.max(0, state.plugins.length - ready - absent)
    return {
      total: state.plugins.length,
      ready,
      running,
      absent,
      optedIn: state.onboarding.optedIn.length,
      chart: [
        { name: copy.pluginsCountImplemented, value: ready },
        { name: copy.pluginsCountRunning, value: running },
        { name: copy.pluginsCountOptedIn, value: state.onboarding.optedIn.length },
        { name: copy.pluginsFilterPlanned, value: absent + unobserved },
      ],
    }
  }, [state.plugins, state.onboarding.optedIn, copy])

  const captureUsage = state.storageSummary?.capture?.usage ?? 0
  const logsUsage = state.storageSummary?.logs?.usage ?? 0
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

      {state.onboarding.complete ? null : <OnboardingPanel state={state} />}

      <div className='grid grid-cols-1 gap-4 lg:grid-cols-2'>
        {visibleWidgets.map((id) => {
          const isHidden = layout.hidden.includes(id)
          const idx = layout.widgets.indexOf(id)
          return (
            <FadeUp key={id} delay={idx * 0.04} yOffset={12}>
              <Card
                draggable={editing}
                onDragStart={() => setDragId(id)}
                onDragOver={(event) => {
                  if (editing) event.preventDefault()
                }}
                onDrop={() => reorderDrop(id)}
                className={`${card.className} ${compact ? 'py-4 gap-3' : ''} ${
                  isHidden ? 'opacity-60' : ''
                } ${id === 'modes' ? 'lg:col-span-2' : ''}`}
                data-kind={card.kind}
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
                            {state.selectedRoot ?? (state.storage || copy.storageIdle)}
                          </div>
                        </div>
                        <div className='col-span-2 flex flex-wrap items-center gap-2'>
                          <Badge variant='outline'>
                            {copy.vaultLabel}:{' '}
                            {state.protection?.encrypted
                              ? state.protection.locked
                                ? copy.vaultLocked
                                : copy.vaultUnlocked
                              : copy.vaultUnencrypted}
                          </Badge>
                          <Badge variant='secondary'>{state.storage || copy.storageIdle}</Badge>
                        </div>
                      </div>
                      <p className='text-xs text-muted-foreground'>{copy.recovery}</p>
                    </>
                  ) : null}

                  {id === 'modes' ? (
                    located ? (
                      <ModeControlPanel state={state} />
                    ) : (
                      <p className='text-sm text-muted-foreground'>{copy.widgetsLater}</p>
                    )
                  ) : null}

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
                      {pluginStats.total > 0 ? (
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
                          {state.storageSummary?.pending ? copy.storagePending : copy.storageQuiet}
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
                        {state.service.startsWith('connected') ? null : (
                          <SignalReturn dark={effectiveTheme(state.theme) === 'black-acrylic'} label={copy.service} />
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
  const { notice, run } = useCommandRunner()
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
        return plugin.availability !== 'implementation_absent'
      }
      if (tab === 'planned') {
        return plugin.availability === 'implementation_absent'
      }
      if (tab === 'opted') {
        return state.onboarding.optedIn.includes(plugin.id)
      }
      return true
    })
  }, [batch, search, tab, state.onboarding.optedIn])

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.plugins}</h1>
        <p className='text-sm text-muted-foreground'>{copy.pluginsBody}</p>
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
                  const optedIn = state.onboarding.optedIn.includes(plugin.id)
                  const route = pluginRoute(plugin.id)
                  return (
                    <TableRow key={plugin.id}>
                      <TableCell>
                        <Checkbox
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
                            void run({ command: 'opt-in', ids })
                          }}
                        />
                      </TableCell>
                      <TableCell className='font-medium'>{plugin.name}</TableCell>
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
          <InkSwitch
            checked={state.onboarding.rescue}
            dark={dark}
            label={copy.rescue}
            onChange={(enabled) => void run({ command: 'set-rescue', enabled })}
          />
        </AlertDescription>
      </Alert>
      {notice ? <p className='text-sm text-destructive'>{notice}</p> : null}
    </section>
  )
}

export function ServicePage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const card = cardSurface(state.theme)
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
                <SignalReturn
                  dark={effectiveTheme(state.theme) === 'black-acrylic'}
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
  const card = cardSurface(state.theme)
  const dark = activeTheme === 'black-acrylic'
  const { notice, busy, run } = useCommandRunner()
  const [vaultPassword, setVaultPassword] = useState('')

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
                  disabled={busy || !vaultPassword}
                  onClick={async () => {
                    const res = await run({ command: 'vault-unlock', password: vaultPassword })
                    if (res.ok) setVaultPassword('')
                  }}
                >
                  <Unlock className='size-4' />
                  {copy.vaultUnlockAction}
                </Button>
              </>
            ) : (
              <Button type='button' variant='outline' onClick={() => void run({ command: 'vault-lock' })}>
                <Lock className='size-4' />
                {copy.vaultLockAction}
              </Button>
            )}
          </CardContent>
        </Card>
      ) : null}

      {state.settings.monitoredRoots.length > 0 ? (
        <Card className={card.className} data-kind={card.kind}>
          <CardContent className='pt-6'>
            <ScopeForm copy={copy} scope={state.onboarding.scope} dark={dark} />
          </CardContent>
        </Card>
      ) : null}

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
      {notice ? <p className='text-sm text-destructive'>{notice}</p> : null}
    </section>
  )
}
