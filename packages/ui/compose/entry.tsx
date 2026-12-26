import { createRoot } from 'react-dom/client'
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { ActivityPage, DependencyPage, SecurityPage, SharedActivityPage } from './activity-page'
import { AnalyticsPage } from './bento-widgets'
import { CapturePolicyPage } from './capture-policy-page'
import { DisksPage } from './disks-page'
import { FilterPage } from './filter-page'
import { HistoryPage } from './history-page'
import { NetworkPage } from './network-page'
import { ScriptPage } from './script-page'
import { OverviewPage, PluginsPage, ServicePage, SettingsPage, Shell } from './shell'
import { StoragePage } from './storage-page'
import { TagPage } from './tag-page'
import { SelfUsagePage, TelemetryPage } from './telemetry-page'

const rootRoute = createRootRoute({ component: Shell })
const overviewRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/',
  component: OverviewPage,
})
const analyticsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/analytics',
  component: AnalyticsPage,
})
const historyRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/history',
  component: HistoryPage,
})
const pulseHistoryRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/history/pulse',
  component: () => <HistoryPage pulse />,
})
const pluginsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/plugins',
  component: PluginsPage,
})
const activityRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/activity',
  component: ActivityPage,
})
const sharedActivityRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/activity/shared',
  component: SharedActivityPage,
})
const dependencyRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/activity/dependencies',
  component: DependencyPage,
})
const securityRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/activity/security',
  component: SecurityPage,
})
const telemetryRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/telemetry',
  component: TelemetryPage,
})
const networkRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/network',
  component: NetworkPage,
})
const disksRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/disks',
  component: DisksPage,
})
const serviceRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/service',
  component: ServicePage,
})
const selfUsageRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/self-usage',
  component: SelfUsagePage,
})
const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/settings',
  component: SettingsPage,
})
const capturePolicyRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/settings/capture-policy',
  component: CapturePolicyPage,
})
const scriptsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/scripts',
  component: ScriptPage,
})
const filtersRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/filters',
  component: FilterPage,
})
const tagsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/tags',
  component: TagPage,
})
const storageRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/storage',
  component: StoragePage,
})
const routeTree = rootRoute.addChildren([
  overviewRoute,
  analyticsRoute,
  historyRoute,
  pulseHistoryRoute,
  pluginsRoute,
  activityRoute,
  sharedActivityRoute,
  dependencyRoute,
  securityRoute,
  telemetryRoute,
  networkRoute,
  disksRoute,
  serviceRoute,
  settingsRoute,
  capturePolicyRoute,
  selfUsageRoute,
  scriptsRoute,
  filtersRoute,
  tagsRoute,
  storageRoute,
])
const router = createRouter({
  routeTree,
  history: createMemoryHistory({ initialEntries: ['/'] }),
})

const root = document.getElementById('root')
if (!root) throw new Error('missing root')
createRoot(root).render(<RouterProvider router={router} />)
