import type { Language } from './types'

export type { Language }

export function requestCount(zh: boolean, count: number): string {
  return zh
    ? `本次采样供 ${count} 个请求使用`
    : count === 1 ? '1 request' : `Shared by ${count} requests`
}

export type Copy = {
  product: string
  subtitle: string
  skip: string
  navigation: string
  groupWorkspace: string
  groupMonitoring: string
  groupWorkbench: string
  groupSystem: string
  overview: string
  plugins: string
  activityNav: string
  sharedActivity: string
  dependencyView: string
  securityView: string
  selfUsage: string
  telemetryNav: string
  networkNav: string
  disksNav: string
  filters: string
  tags: string
  scripts: string
  storageNav: string
  service: string
  settings: string
  commandSearch: string
  commandTitle: string
  commandPlaceholder: string
  commandEmpty: string
  quickLanguage: string
  quickTheme: string
  quickNavigate: string
  theme: string
  whiteAcrylic: string
  whiteAcrylicDesc: string
  blackAcrylic: string
  blackAcrylicDesc: string
  liquidGlass: string
  liquidGlassDesc: string
  themeDefaultNotice: string
  themeUnset: string
  language: string
  languageHelp: string
  english: string
  chinese: string
  systemLocaleLabel: string
  languageAutoNote: string
  close: string
  closeAsk: string
  closeTray: string
  closeExit: string
  closePending: string
  closeDialogTitle: string
  dashboardTitle: string
  dashboardSubtitle: string
  dashboardCustomize: string
  dashboardDone: string
  dashboardReset: string
  dashboardDensity: string
  dashboardComfortable: string
  dashboardCompact: string
  dashboardRefresh: string
  dashboardManual: string
  dashboardExportJson: string
  dashboardMoveUp: string
  dashboardMoveDown: string
  dashboardVisible: string
  dashboardHidden: string
  dashboardEmpty: string
  unobserved: string
  sessionBusy: string
  stateFailed: string
  invalidPath: string
  missingScope: string
  invalidExtension: string
  invalidDays: string
  invalidLock: string
  invalidPassword: string
  wrongPassword: string
  unlockFirst: string
  firstRecord: string
  retryEncryption: string
  storageRetry: string
  invalidThreshold: string
  storageSaved: string
  storageDeleted: string
  widgetsLater: string
  widgetWorkspace: string
  widgetModes: string
  widgetPlugins: string
  widgetStorage: string
  widgetService: string
  storage: string
  selectedRootLabel: string
  run: string
  user: string
  privilegeLabel: string
  vaultLabel: string
  vaultEncrypted: string
  vaultUnencrypted: string
  vaultLocked: string
  vaultUnlocked: string
  vaultLockAction: string
  vaultUnlockAction: string
  vaultPasswordPrompt: string
  pluginsEmpty: string
  serviceDown: string
  officialGui: string
  recovery: string
  onboardingTitle: string
  onboardingBody: string
  onboardingProgress: string
  locationLabel: string
  locationHint: string
  languageSelectStepTitle: string
  languageSelectStepBody: string
  useLocation: string
  skipLanguage: string
  skipStep: string
  pluginsBody: string
  pluginsNext: string
  quickTitle: string
  quickDetail: string
  quickDefaults: string
  quickAction: string
  quickScope: string
  advancedSetup: string
  browse: string
  pluginsSwitch: string
  pluginFileBusy: string
  samplerNote: string
  processSamplerNote: string
  samplerCount: string
  samplerPause: string
  samplerResume: string
  samplerLive: string
  samplerPaused: string
  samplerLimited: string
  samplerRetry: string
  pluginUnavailable: string
  pluginNeeded: string
  pluginSession: string
  scriptMissing: string
  pluginsScope: string
  pluginsScopeMissingPrefix: string
  pluginsScopeNeedRoots: string
  pluginsScopeNeedInterfaces: string
  pluginsScopeNeedProcess: string
  pluginsScopeGoSettings: string
  pluginsSummarySelectable: string
  pluginsSummaryRunning: string
  pluginsSummaryScope: string
  pluginsSummaryDisabled: string
  pluginsSummaryRescueOff: string
  pluginsSummaryRescueOn: string
  pluginReload: string
  pluginReloading: string
  pluginReloadSuccess: string
  pluginReloadFailed: string
  pluginReloadInProcess: string
  pluginsActive: string
  pluginsOff: string
  rescue: string
  rescueBody: string
  rescueWarning: string
  scopeTitle: string
  scopeBody: string
  rootsLabel: string
  typesLabel: string
  processesLabel: string
  softwareLabel: string
  registryLabel: string
  interfacesLabel: string
  watchProcesses: string
  saveScope: string
  retentionLabel: string
  retentionBody: string
  bootLabel: string
  encryptionLabel: string
  encryptionBody: string
  encryptionPassword: string
  autoLock: string
  mcpLabel: string
  baselineTitle: string
  baselineBody: string
  buildBaseline: string
  modeTitle: string
  modeBody: string
  live: string
  history: string
  pause: string
  resume: string
  stopCollection: string
  paused: string
  stopped: string
  collectors: string
  drivers: string
  markers: string
  emptyMarkers: string
  noLossButton: string
  step: string
  markerSequence: string
  markerActivity: string
  markerReason: string
  markerReleaseDrivers: string
  pluginsSearch: string
  pluginsFilterAll: string
  pluginsFilterImplemented: string
  pluginsFilterPlanned: string
  pluginsFilterOptedIn: string
  pluginsColId: string
  pluginsColName: string
  pluginsColPlan: string
  pluginsColState: string
  pluginsColPhase: string
  pluginsColOptIn: string
  pluginsColGrants: string
  pluginsColPage: string
  pluginsOpenPage: string
  pluginsCountTotal: string
  pluginsCountImplemented: string
  pluginsCountRunning: string
  pluginsCountOptedIn: string
  pluginsCatalogChartTitle: string
  pluginsCatalogChartHint: string
  activityTitle: string
  activityBody: string
  activityScopeTitle: string
  activityCollectorsTitle: string
  activityExportCsv: string
  activityExportJson: string
  startupTitle: string
  startupTree: string
  startupCount: string
  startupMissed: string
  startupService: string
  startupScope: string
  startupBody: string
  startupLatency: string
  startupCpu: string
  startupRss: string
  startupPeak: string
  startupIo: string
  startupSaved: string
  startupPending: string
  startupFailed: string
  telemetryTitle: string
  telemetryBody: string
  telemetryHealthAction: string
  telemetryBudgetAction: string
  telemetryIdleHint: string
  telemetryKey: string
  telemetryValue: string
  networkTitle: string
  networkBody: string
  networkObserve: string
  networkTopology: string
  networkPolicy: string
  networkDiscover: string
  networkIdleHint: string
  disksTitle: string
  disksBody: string
  disksObserve: string
  disksSmart: string
  disksIo: string
  disksBudget: string
  volumeCount: string
  freeSpace: string
  totalSpace: string
  volumeMount: string
  volumeFs: string
  disksIdleHint: string
  disksChartTitle: string
  filtersTitle: string
  filtersBody: string
  filtersField: string
  filtersValue: string
  filtersSave: string
  filtersShow: string
  filtersIdle: string
  filtersInclude: string
  filtersExclude: string
  filtersKept: string
  filtersAvoided: string
  filtersOverhead: string
  scriptsTitle: string
  scriptsBody: string
  scriptsSource: string
  scriptsName: string
  scriptsPrefix: string
  scriptsCheck: string
  scriptsDiagnose: string
  scriptsHighlight: string
  scriptsComplete: string
  scriptsSave: string
  scriptsIdle: string
  scriptsNew: string
  scriptsEnable: string
  scriptsDisable: string
  scriptsRun: string
  scriptsDebug: string
  scriptsLine: string
  scriptsStep: string
  scriptsContinue: string
  scriptsStop: string
  scriptsTrigger: string
  scriptsInstructions: string
  scriptsSaved: string
  scriptsOutput: string
  scriptsFailed: string
  scriptsMissing: string
  pluginInstructions: string
  setupContinue: string
  setupLater: string
  scriptsPresets: string
  tagsTitle: string
  tagsBody: string
  tagsSubject: string
  tagsReason: string
  tagsSource: string
  tagsConfidence: string
  tagsEvidence: string
  tagsPacket: string
  tagsKind: string
  tagsAttribution: string
  tagsApply: string
  tagsIdle: string
  tagsSafety: string
  storageTitle: string
  storageBody: string
  storageIdle: string
  storagePending: string
  storageQuiet: string
  storagePlugin: string
  storageUsage: string
  storageArmed: string
  storageCrossed: string
  storageNext: string
  storageProposal: string
  storageDeletable: string
  storageHeld: string
  storageCaptureFirst: string
  storageCaptureRepeat: string
  storageLogFirst: string
  storageLogRepeat: string
  storageSave: string
  storageDeclineCapture: string
  storageDeclineLogs: string
  storageRefresh: string
  storageSelection: string
  storagePropose: string
  storageConfirm: string
  storageConfirmDialogTitle: string
  storageConfirmDialogBody: string
  storageCancel: string
  storageChartTitle: string
  yes: string
  no: string
  none: string
  loading: string
  errorLabel: string
  refresh: string
  honestStateNote: string
  styleStudioTitle: string
  styleStudioSubtitle: string
  styleResetDefaults: string
  styleBackdropTitle: string
  styleBackdropDesktop: string
  styleBackdropAurora: string
  styleTitlebarLabel: string
  styleSidebarLabel: string
  styleWhitePresetLabel: string
  styleBlackPresetLabel: string
  styleGlassPresetLabel: string
  styleCardLabel: string
  styleTableLabel: string
  styleControlsLabel: string
  styleEntranceLabel: string
  styleHoverLabel: string
  styleSwitchLabel: string
  styleConfirmLabel: string
  styleLoaderLabel: string
  styleRadiusLabel: string
  styleBlurLabel: string
  styleOpacityLabel: string
  winMinimize: string
  winMaximize: string
  winClose: string
  storageHoldToConfirm: string
  storageHoldConfirmed: string
  appArchiveNav: string
  appArchiveTitle: string
  appArchiveSubtitle: string
  appArchiveSharedLink: string
  appArchiveTabApps: string
  appArchiveTabShared: string
  appArchiveTabPins: string
  appArchiveEmptyApps: string
  appArchiveEmptyShared: string
  appArchiveEmptyPins: string
  appArchiveSingleCountBadge: string
  appArchiveStaleDeleted: string
  pinAction: string
  pinDialogTitle: string
  pinDialogSubtitle: string
  pinPreviewAction: string
  pinConfirmAction: string
  pinReleaseAction: string
  pinReleaseConfirmTitle: string
  pinReleaseConfirmBody: string
  pinNoticeNoRecover: string
  pinNoticeNoAuth: string
  pinNoticeAcknowledge: string
}

const en: Copy = {
  product: 'WinStrata',
  subtitle: 'Official GUI Console',
  skip: 'Skip to Main',
  navigation: 'Navigation',
  groupWorkspace: 'Workspace',
  groupMonitoring: 'Monitoring & Telemetry',
  groupWorkbench: 'Workbench & Policies',
  groupSystem: 'System',
  overview: 'Dashboard',
  plugins: 'Plugins',
  activityNav: 'System & Activity',
  sharedActivity: 'Running apps in scope',
  dependencyView: 'Program dependencies',
  securityView: 'Security status',
  selfUsage: 'Self-monitoring',
  telemetryNav: 'Pulse, Health & Budget',
  networkNav: 'Network',
  disksNav: 'Disks & SMART',
  filters: 'Filters',
  tags: 'Tags',
  scripts: 'Scripts',
  storageNav: 'Storage',
  service: 'Service & Modes',
  settings: 'Settings',
  commandSearch: 'Quick Search',
  commandTitle: 'Command & Navigation',
  commandPlaceholder: 'Jump to page, switch theme or language…',
  commandEmpty: 'No matching routes or actions.',
  quickLanguage: 'Language',
  quickTheme: 'Theme',
  quickNavigate: 'Open',
  theme: 'Theme',
  whiteAcrylic: 'White Acrylic',
  whiteAcrylicDesc: 'Default light rounded acrylic panels with clean studio contrast.',
  blackAcrylic: 'Black Acrylic',
  blackAcrylicDesc: 'Dark obsidian frosted panels with high-legibility light ink.',
  liquidGlass: 'Liquid Glass',
  liquidGlassDesc: 'Glasswork clear backdrop refraction with SVG rim lens buttons.',
  themeDefaultNotice: 'Initial default is White Acrylic until you pick and save a preference.',
  themeUnset: 'No theme preference saved yet; rendering default White Acrylic.',
  language: 'Language',
  languageHelp: 'Auto-follows Windows display language when unset; explicit choice persists immediately across restarts.',
  english: 'English',
  chinese: '简体中文',
  systemLocaleLabel: 'Detected OS locale',
  languageAutoNote: 'Auto-selected from system locale',
  close: 'When the window closes',
  closeAsk: 'Ask every time',
  closeTray: 'Keep running in tray',
  closeExit: 'Exit safely',
  closePending: 'Close requested. Choose whether to keep WinStrata in the system tray or flush buffers and exit.',
  closeDialogTitle: 'Window Close Action',
  dashboardTitle: 'Operations Dashboard',
  dashboardSubtitle: 'Live host status, real plugin telemetry, and customizable workspace layout.',
  dashboardCustomize: 'Customize Layout',
  dashboardDone: 'Finish Editing',
  dashboardReset: 'Reset Layout',
  dashboardDensity: 'Density',
  dashboardComfortable: 'Comfortable',
  dashboardCompact: 'Compact',
  dashboardRefresh: 'Refresh',
  dashboardManual: 'Manual',
  dashboardExportJson: 'Export JSON',
  dashboardMoveUp: 'Move Up',
  dashboardMoveDown: 'Move Down',
  dashboardVisible: 'Visible',
  dashboardHidden: 'Hidden',
  dashboardEmpty: 'Customize which real host widgets appear on your home console.',
  unobserved: 'Not observed',
  sessionBusy: 'WinStrata is already using this workspace. Return to the other window or open it from the system tray. After exiting there, refresh here.',
  stateFailed: 'Cannot read the current workspace. Check its location and access, then refresh.',
  invalidPath: 'Enter the full path to a local folder with an accessible parent.',
  missingScope: 'Enter at least one folder to monitor. You can change it later in Settings.',
  invalidExtension: 'Enter one short extension per line, e.g. txt or jpg.',
  invalidDays: 'Enter whole days from 1 to 4294967295, or leave blank to keep indefinitely.',
  invalidLock: 'Enter whole seconds from 0 to 604800. Use 0 to turn off auto-lock.',
  invalidPassword: 'Use a password of 8 to 1024 bytes.',
  wrongPassword: 'Incorrect password. Try again.',
  unlockFirst: 'Unlock the vault in Settings to continue.',
  firstRecord: 'This workspace already has records. To enable encryption, start with an empty workspace.',
  retryEncryption: 'Use the original password to finish setup. The saved auto-lock time will stay in effect.',
  storageRetry: 'Check the values and refresh storage status before trying again.',
  invalidThreshold: 'Enter whole byte counts from 1 to 1,000,000,000,000,000.',
  storageSaved: 'Thresholds saved.',
  storageDeleted: 'Confirmed cleanup completed.',
  widgetsLater: 'Finish setup on the dashboard to use monitoring controls.',
  widgetWorkspace: 'Workspace & Vault',
  widgetModes: 'Capture Modes & Gap Markers',
  widgetPlugins: 'Official 25-Plugin Matrix',
  widgetStorage: 'Storage & Retention Guard',
  widgetService: 'Service IPC & Collectors',
  storage: 'Storage State',
  selectedRootLabel: 'Workspace Directory',
  run: 'Run Mode',
  user: 'User',
  privilegeLabel: 'Privilege',
  vaultLabel: 'Vault Encryption',
  vaultEncrypted: 'Encrypted',
  vaultUnencrypted: 'Plaintext workspace',
  vaultLocked: 'Locked',
  vaultUnlocked: 'Unlocked',
  vaultLockAction: 'Lock Vault',
  vaultUnlockAction: 'Unlock Vault',
  vaultPasswordPrompt: 'Enter vault passphrase',
  pluginsEmpty: 'Plugin reports were not read.',
  serviceDown: 'Service did not answer.',
  officialGui: 'Built-in default & recovery GUI',
  recovery: 'Protected built-in recovery shell.',
  onboardingTitle: 'Set up WinStrata',
  onboardingBody: 'Save data locally and choose what to monitor.',
  onboardingProgress: 'Step',
  locationLabel: 'Storage Directory (Absolute Path)',
  locationHint: 'Example: D:\\WinStrataData — must be on an existing accessible local directory.',
  languageSelectStepTitle: '1. Select Display Language & Storage Root',
  languageSelectStepBody: 'Choose Simplified Chinese or English first, then enter your workspace directory.',
  useLocation: 'Use This Location',
  skipLanguage: 'Use Folder with System Language',
  skipStep: 'Skip This Step',
  pluginsBody: 'Choose plugins to use for this workspace. You can change them later in Plugins.',
  pluginsNext: 'Save selection and continue',
  quickTitle: 'Quick setup',
  quickDetail: 'Choose where to save data and which folder to monitor. Quick start enables performance, health and budget monitoring, with no automatic startup, network discovery or scripts.',
  quickDefaults: 'Data stays on this PC and is kept indefinitely. For encryption or different settings, choose custom setup before recording.',
  quickAction: 'Start monitoring',
  quickScope: 'Folder to monitor',
  advancedSetup: 'Custom setup',
  browse: 'Browse…',
  pluginsSwitch: 'Switch a plugin on or off here. While live, changes take effect immediately. Otherwise selected plugins start the next time you choose Live.',
  pluginFileBusy: 'The settings file is in use. Wait for it to become available, check the current selection, then try the switch again.',
  samplerNote: 'Live only. Only the number of successful samples and source status are shown. Pausing this plugin leaves the others running.',
  processSamplerNote: 'Live view only. The count includes successful process list scans. On Windows, thread and module details are read when requested. Pausing here leaves other plugins running.',
  samplerCount: 'Samples',
  samplerPause: 'Pause this plugin',
  samplerResume: 'Resume this plugin',
  samplerLive: 'Collecting. The count refreshes every two seconds.',
  samplerPaused: 'Paused. Resume to continue in this session.',
  samplerLimited: 'Some items could not be read. The count includes partial samples.',
  samplerRetry: 'Check the scope and access. Turn the plugin off and on to retry.',
  pluginUnavailable: 'No live control on this page',
  pluginNeeded: 'Permissions needed',
  pluginSession: 'Rules apply to this monitoring session.',
  scriptMissing: 'An interpreter is unavailable. You can still edit scripts.',
  pluginsScope: 'Set monitoring scope',
  pluginsScopeMissingPrefix: 'Missing prerequisite:',
  pluginsScopeNeedRoots: 'folder root',
  pluginsScopeNeedInterfaces: 'network interface',
  pluginsScopeNeedProcess: 'process watch or process name',
  pluginsScopeGoSettings: 'Configure in Settings',
  pluginsSummarySelectable: 'Selectable',
  pluginsSummaryRunning: 'Running',
  pluginsSummaryScope: 'Need scope',
  pluginsSummaryDisabled: 'Disabled',
  pluginsSummaryRescueOff: 'StrataRescue stays default-off.',
  pluginsSummaryRescueOn: 'StrataRescue is manually turned on.',
  pluginReload: 'Reload',
  pluginReloading: 'Reloading…',
  pluginReloadSuccess: 'Reloaded',
  pluginReloadFailed: 'Reload failed',
  pluginReloadInProcess: 'in-process',
  pluginsActive: 'Enabled',
  pluginsOff: 'Off',
  rescue: 'StrataRescue',
  rescueBody: 'Rescue stays excluded from batch enablement and remains off unless explicitly chosen.',
  rescueWarning: 'StrataRescue is restricted and managed separately on the trusted host.',
  scopeTitle: 'Collection Scope',
  scopeBody: 'Only selected directories, extensions, processes, software, registry keys, and interfaces are eligible.',
  rootsLabel: 'Directories (one absolute path per line)',
  typesLabel: 'File extensions (one per line, e.g. txt, blank for all)',
  processesLabel: 'Process names',
  softwareLabel: 'Software names',
  registryLabel: 'Current-user registry keys',
  interfacesLabel: 'Network interface names (one per line)',
  watchProcesses: 'Watch processes under selected directories',
  saveScope: 'Save Scope',
  retentionLabel: 'Retention days',
  retentionBody: 'Leave blank for indefinite retention.',
  bootLabel: 'Start at login',
  encryptionLabel: 'Enable Encryption',
  encryptionBody: 'Choose encryption before any records are saved. Keep your password safe. You need it when you reopen this workspace.',
  encryptionPassword: 'Encryption passphrase',
  autoLock: 'Auto-lock seconds (0 = stay unlocked)',
  mcpLabel: 'Opt in to MCP (StrataMCP)',
  baselineTitle: 'Initial Baseline',
  baselineBody: 'Builds metadata entries inside your selected scope labeled "reconstructed". Registry, services, drivers, and tasks stay un-scanned here.',
  buildBaseline: 'Build Selected Baseline',
  modeTitle: 'Collection Mode & Control',
  modeBody: 'Switching to History or Stop flushes buffers and records an explicit gap marker; driver release is requested only when subscribed in this session.',
  live: 'Live',
  history: 'History',
  pause: 'Pause',
  resume: 'Resume',
  stopCollection: 'Stop',
  paused: 'Paused',
  stopped: 'Stopped',
  collectors: 'Collectors',
  drivers: 'Drivers',
  markers: 'Mode & Gap Markers',
  emptyMarkers: 'No mode markers recorded yet.',
  noLossButton: 'Loss, failure, and pause gaps are recorded distinctly from real state.',
  step: 'Current Step',
  markerSequence: 'Seq',
  markerActivity: 'Activity',
  markerReason: 'Reason',
  markerReleaseDrivers: 'Release Drivers',
  pluginsSearch: 'Filter by id, name, or plan…',
  pluginsFilterAll: 'All except Rescue',
  pluginsFilterImplemented: 'Implemented',
  pluginsFilterPlanned: 'Planned (absent)',
  pluginsFilterOptedIn: 'Opted-In',
  pluginsColId: 'Plugin ID',
  pluginsColName: 'Name',
  pluginsColPlan: 'Plan',
  pluginsColState: 'Availability',
  pluginsColPhase: 'Phase',
  pluginsColOptIn: 'Enabled',
  pluginsColGrants: 'Permissions',
  pluginsColPage: 'View',
  pluginsOpenPage: 'Open',
  pluginsCountTotal: 'Total Official',
  pluginsCountImplemented: 'Ready / Present',
  pluginsCountRunning: 'Running / Paused',
  pluginsCountOptedIn: 'Opted-In',
  pluginsCatalogChartTitle: 'Official Catalog Availability',
  pluginsCatalogChartHint: 'Live classification from PluginHost::list()',
  activityTitle: 'System & Activity Observability',
  activityBody: 'Status and active collection scope for process, services, startup, trace, registry, and environment observers.',
  activityScopeTitle: 'Configured Scope Targets',
  activityCollectorsTitle: 'Implemented System Observers (PR 018–023)',
  activityExportCsv: 'Export CSV',
  activityExportJson: 'Export JSON',
  startupTitle: 'Desktop startup',
  startupTree: 'Desktop & child processes',
  startupCount: 'Processes sampled',
  startupMissed: 'Missing branches',
  startupService: 'Connected service',
  startupScope: 'Resident totals can include shared pages more than once. The service is shown separately. CPU time and I/O cover process lifetimes. A dash means unavailable.',
  startupBody: 'Desktop host at the first local state request. I/O shows logical transfers.',
  startupLatency: 'Time to first state',
  startupCpu: 'CPU time',
  startupRss: 'Resident memory',
  startupPeak: 'Peak resident memory',
  startupIo: 'Reads / writes',
  startupSaved: 'Saved locally in logs/desktop-startup.log',
  startupPending: 'In memory until a storage folder is available.',
  startupFailed: 'Could not save this sample. Check folder permissions and free space.',
  telemetryTitle: 'Pulse, Health & Resource Budget',
  telemetryBody: 'Inspect hardware/system telemetry (strata.pulse), internal Core bus/scheduler health (strata.health), and budget limits (strata.budget).',
  telemetryHealthAction: 'Query Health Counters',
  telemetryBudgetAction: 'Evaluate current budget',
  telemetryIdleHint: 'Select the plugin in Plugins, then start live monitoring from the dashboard.',
  telemetryKey: 'Metric',
  telemetryValue: 'Observed Value',
  networkTitle: 'Network Monitoring (StrataNet)',
  networkBody: 'Check interface activity, routing summaries, capture policy and discovery status. Viewing status does not start a network scan.',
  networkObserve: 'Observe Network Snapshot',
  networkTopology: 'Query Topology',
  networkPolicy: 'Inspect Capture Policy',
  networkDiscover: 'Discovery status',
  networkIdleHint: 'Save a network interface in Settings, select StrataNet in Plugins and start live monitoring.',
  disksTitle: 'Disks, SMART & Write Attribution (StrataDisk)',
  disksBody: 'Inspect physical disk health, NVMe/ATA SMART telemetry, logical volumes, per-process I/O attribution, and WinStrata vs external write share.',
  disksObserve: 'Observe Drives & Volumes',
  disksSmart: 'Query SMART Health',
  disksIo: 'Query Process I/O',
  disksBudget: 'Query Disk Budget',
  volumeCount: 'Volumes',
  freeSpace: 'Available',
  totalSpace: 'Total',
  volumeMount: 'Mount',
  volumeFs: 'File system',
  disksIdleHint: 'Select StrataDisk in Plugins and start live monitoring. Unavailable SMART readings stay empty.',
  disksChartTitle: 'Volume Capacity Breakdown',
  filtersTitle: 'StrataFilter Rules',
  filtersBody: 'Configure live capture filter rules without auto-enabling the plugin. Self-writes stay suppressed when idle.',
  filtersField: 'Match Field',
  filtersValue: 'Match Value',
  filtersSave: 'Save Filter Rule',
  filtersShow: 'Show Counters',
  filtersIdle: 'Filter not running',
  filtersInclude: 'Include',
  filtersExclude: 'Exclude',
  filtersKept: 'Kept',
  filtersAvoided: 'Avoided',
  filtersOverhead: 'Overhead',
  scriptsTitle: 'StrataScript Workbench',
  scriptsBody: 'Edit, diagnose, syntax-highlight, and complete Python, JavaScript, and TypeScript scripts cleanly on the trusted runtime. Built-in presets stay empty.',
  scriptsSource: 'Script Source',
  scriptsName: 'Script Name',
  scriptsPrefix: 'Completion Prefix',
  scriptsCheck: 'Check Presets',
  scriptsDiagnose: 'Diagnose',
  scriptsHighlight: 'Highlight',
  scriptsComplete: 'Complete',
  scriptsSave: 'Save Source',
  scriptsIdle: 'Workbench not running',
  scriptsNew: 'New script',
  scriptsEnable: 'Enable script',
  scriptsDisable: 'Disable script',
  scriptsRun: 'Run',
  scriptsDebug: 'Start debugging',
  scriptsLine: 'Break at line',
  scriptsStep: 'Step',
  scriptsContinue: 'Continue',
  scriptsStop: 'Stop debugging',
  scriptsTrigger: 'Trigger once',
  scriptsInstructions: 'Save and enable a script to run it. Disable it before editing.',
  scriptsSaved: 'Saved',
  scriptsOutput: 'Output',
  scriptsFailed: 'Could not complete this action. Check the script, workspace and runtime.',
  scriptsMissing: 'The configured Python or Node.js runtime is unavailable.',
  pluginInstructions: 'Turn on this plugin in Plugins, then start monitoring on the dashboard.',
  setupContinue: 'Save and continue',
  setupLater: 'Available in a later release',
  scriptsPresets: 'Presets',
  tagsTitle: 'StrataTag Attribution',
  tagsBody: 'Attach explicit attribution tags with evidence to events, packets, files, or processes. Absence of a tag is never treated as safety.',
  tagsSubject: 'Subject',
  tagsReason: 'Reason',
  tagsSource: 'Source',
  tagsConfidence: 'Confidence',
  tagsEvidence: 'Evidence',
  tagsPacket: 'Packet ID (only when kind = packet)',
  tagsKind: 'Target Kind',
  tagsAttribution: 'Attribution Basis',
  tagsApply: 'Apply Tag',
  tagsIdle: 'StrataTag not running',
  tagsSafety: 'safety none',
  storageTitle: 'StrataStorage Capacity & Retention',
  storageBody: 'Configure capture & saved-log warning thresholds, review cleanup proposals, and require explicit confirmation on the trusted host before deletion.',
  storageIdle: 'Storage not selected',
  storagePending: 'Threshold Pending',
  storageQuiet: 'Within Thresholds',
  storagePlugin: 'Storage program idle',
  storageUsage: 'Current Usage (Captures / Logs)',
  storageArmed: 'Armed Threshold (Captures / Logs)',
  storageCrossed: 'Crossed Count (Captures / Logs)',
  storageNext: 'Next Warning (Captures / Logs)',
  storageProposal: 'Active Proposal',
  storageDeletable: 'Deletable',
  storageHeld: 'Held',
  storageCaptureFirst: 'Capture first threshold (bytes)',
  storageCaptureRepeat: 'Capture repeat step (bytes)',
  storageLogFirst: 'Saved-log first threshold (bytes)',
  storageLogRepeat: 'Saved-log repeat step (bytes)',
  storageSave: 'Save Thresholds',
  storageDeclineCapture: 'Decline Capture Alert',
  storageDeclineLogs: 'Decline Log Alert',
  storageRefresh: 'Refresh Status',
  storageSelection: 'Selected IDs (comma-separated)',
  storagePropose: 'Propose Cleanup Scope',
  storageConfirm: 'Confirm Deletion',
  storageConfirmDialogTitle: 'Confirm Trusted Host Deletion',
  storageConfirmDialogBody: 'Proposals never delete data automatically. Confirm permanent deletion of the reviewed proposal?',
  storageCancel: 'Cancel',
  storageChartTitle: 'Storage Usage vs Armed Thresholds',
  yes: 'Yes',
  no: 'No',
  none: 'None',
  loading: 'Loading…',
  errorLabel: 'Error',
  refresh: 'Refresh',
  honestStateNote: 'Real host state — features awaiting later implementation plans report honest absent/idle status.',
  styleStudioTitle: 'Appearance & Component Slot Studio',
  styleStudioSubtitle: 'Pick the look of every UI block, switch Win11 desktop translucency vs built-in aurora backdrop, and swap Amicro / Glasswork / UI Moments controls live.',
  styleResetDefaults: 'Reset Confirmed Defaults',
  styleBackdropTitle: 'Window Backdrop & Translucency',
  styleBackdropDesktop: 'Win11 Desktop Acrylic / Mica',
  styleBackdropAurora: 'Built-in Soft Aurora Backdrop',
  styleTitlebarLabel: 'Frameless Titlebar',
  styleSidebarLabel: 'Sidebar Layout',
  styleWhitePresetLabel: 'White Acrylic Variant',
  styleBlackPresetLabel: 'Black Acrylic Variant',
  styleGlassPresetLabel: 'Liquid Glass Variant',
  styleCardLabel: 'Cards & KPI Containers',
  styleTableLabel: 'Data Table Density',
  styleControlsLabel: 'Buttons & Controls Shape',
  styleEntranceLabel: 'Page Entrance Animation (Amicro)',
  styleHoverLabel: 'Card Hover Motion (Amicro)',
  styleSwitchLabel: 'Switch Control Style',
  styleConfirmLabel: 'Deletion Confirmation Style',
  styleLoaderLabel: 'Waiting Loader (18 UI Moments Originals)',
  styleRadiusLabel: 'Corner Radius (px)',
  styleBlurLabel: 'Frosted Blur (px)',
  styleOpacityLabel: 'Panel Opacity (%)',
  winMinimize: 'Minimize',
  winMaximize: 'Maximize / Restore',
  winClose: 'Close',
  storageHoldToConfirm: 'Hold to Confirm Deletion',
  storageHoldConfirmed: 'Confirmed',
  appArchiveNav: 'App archives & pins',
  appArchiveTitle: 'Per-App Archives & Shared Files',
  appArchiveSubtitle: 'Folded per-app sessions and windowed segments, single-counted shared DLL links, and read-only previewed pin protection.',
  appArchiveSharedLink: 'Shared DLL archive',
  appArchiveTabApps: 'App archives',
  appArchiveTabShared: 'Shared files & DLLs',
  appArchiveTabPins: 'Pin protection',
  appArchiveEmptyApps: 'No archived app records match the current filters.',
  appArchiveEmptyShared: 'No shared files or DLL links match the current filters.',
  appArchiveEmptyPins: 'No pin protection records exist yet.',
  appArchiveSingleCountBadge: 'counted once globally',
  appArchiveStaleDeleted: 'Deleted · stale ref',
  pinAction: 'Pin protection',
  pinDialogTitle: 'Preview & Confirm Pin Protection',
  pinDialogSubtitle: 'Run a read-only preview of impacted records first, then confirm to protect retained items from future tiering.',
  pinPreviewAction: 'Generate read-only preview',
  pinConfirmAction: 'Confirm pin protection',
  pinReleaseAction: 'Release pin',
  pinReleaseConfirmTitle: 'Release Pin Protection',
  pinReleaseConfirmBody: 'Releasing only changes the pin status to released. Zero historical records will be deleted.',
  pinNoticeNoRecover: 'Pin protection covers retained in-scope records only and never recovers dropped or live-only data.',
  pinNoticeNoAuth: 'Pin protection never authorizes deletion or packet capture; releasing or expiring updates status only with zero automatic deletion.',
  pinNoticeAcknowledge: 'I have reviewed the read-only impact preview and understand these two boundaries.',
}

const zh: Copy = {
  product: 'WinStrata',
  subtitle: '官方控制台',
  skip: '跳到主内容',
  navigation: '功能导航',
  groupWorkspace: '工作台概览',
  groupMonitoring: '系统监测与遥测',
  groupWorkbench: '策略与分析工具',
  groupSystem: '系统管理',
  overview: '仪表盘概览',
  plugins: '插件中心',
  activityNav: '系统与活动',
  sharedActivity: '监测范围内的运行软件',
  dependencyView: '程序依赖',
  securityView: '安全状况',
  selfUsage: '自身监控',
  telemetryNav: '性能、自检与预算',
  networkNav: '网络监测',
  disksNav: '磁盘与健康 (SMART)',
  filters: '过滤规则',
  tags: '标记标注',
  scripts: '脚本工作台',
  storageNav: '存储与清理',
  service: '服务与模式',
  settings: '设置与外观',
  commandSearch: '快捷搜索',
  commandTitle: '快捷导航与命令面板',
  commandPlaceholder: '搜索页面路由、切换主题或语言…',
  commandEmpty: '没有匹配的页面或操作。',
  quickLanguage: '切换语言',
  quickTheme: '切换主题',
  quickNavigate: '打开',
  theme: '外观主题',
  whiteAcrylic: '白色圆角亚克力',
  whiteAcrylicDesc: '默认初始主题：明亮通透的浅色磨砂面板，清晰稳定。',
  blackAcrylic: '黑色圆角亚克力',
  blackAcrylicDesc: '深邃暗夜磨砂面板，高对比度文字与暗色调边界。',
  liquidGlass: '液态玻璃',
  liquidGlassDesc: 'Glasswork 光学折射质感与边缘高光透镜按钮。',
  themeDefaultNotice: '默认使用白色圆角亚克力；点击任一主题卡片即可保存持久化偏好。',
  themeUnset: '尚未手动保存主题偏好；当前按默认“白色圆角亚克力”渲染。',
  language: '显示语言',
  languageHelp: '未指定时自动跟随操作系统区域语言（中文 Windows 默认打开即简体中文）；手动切换后立即持久化并同步引导记录。',
  english: 'English',
  chinese: '简体中文',
  systemLocaleLabel: '检测到系统语言区域',
  languageAutoNote: '已自动匹配系统语言',
  close: '关闭窗口时行为',
  closeAsk: '每次询问',
  closeTray: '最小化到系统托盘继续运行',
  closeExit: '安全落盘并完全退出',
  closePending: '收到关闭窗口请求。请选择留在系统托盘运行，或立即落盘记录缺口后安全退出。',
  closeDialogTitle: '确认关闭方式',
  dashboardTitle: '运行监控仪表盘',
  dashboardSubtitle: '实时显示本地宿主状态、25 个官方插件就绪度与可自定义卡片布局。',
  dashboardCustomize: '自定义布局',
  dashboardDone: '完成编辑',
  dashboardReset: '重置默认布局',
  dashboardDensity: '界面密度',
  dashboardComfortable: '舒适',
  dashboardCompact: '紧凑',
  dashboardRefresh: '轮询频率',
  dashboardManual: '仅手动',
  dashboardExportJson: '导出状态 JSON',
  dashboardMoveUp: '上移',
  dashboardMoveDown: '下移',
  dashboardVisible: '已显示',
  dashboardHidden: '已隐藏',
  dashboardEmpty: '可自由调整各真实数据卡片的显示/隐藏、排列顺序、紧凑度与刷新间隔。',
  unobserved: '尚未检测',
  sessionBusy: 'WinStrata 已在使用这个工作区。请切回原窗口，或从系统托盘打开它。如果要改用此窗口，请先退出原窗口，再点刷新。',
  stateFailed: '无法读取当前工作区。请检查目录及访问权限，然后刷新。',
  invalidPath: '请填写本地文件夹的完整路径，并确认上一级目录存在且可访问。',
  missingScope: '请至少填写一个要监视的目录。之后可在设置中修改。',
  invalidExtension: '请每行填写一个简短的扩展名，例如 txt 或 jpg。',
  invalidDays: '请填写 1 到 4294967295 之间的整数天数。留空表示无限期保留。',
  invalidLock: '请填写 0 到 604800 之间的整数秒数。填 0 表示关闭自动锁定。',
  invalidPassword: '口令长度应为 8 到 1024 字节。',
  wrongPassword: '口令不正确，请重试。',
  unlockFirst: '请先在设置中解锁保险库。',
  firstRecord: '此工作区已有记录。启用加密需要使用空工作区。',
  retryEncryption: '请用原口令继续完成设置。自动锁定时间将沿用已保存的值。',
  storageRetry: '请检查输入，刷新存储状态后重试。',
  invalidThreshold: '请输入 1 到 1,000,000,000,000,000 之间的整数，单位为字节。',
  storageSaved: '已保存阈值。',
  storageDeleted: '已完成确认的清理操作。',
  widgetsLater: '请先在仪表盘完成首次设置，再使用监控功能。',
  widgetWorkspace: '工作区与保险库状态',
  widgetModes: '采集模式与缺口标记',
  widgetPlugins: '官方插件目录统计',
  widgetStorage: '存储空间与阈值告警',
  widgetService: '系统服务 IPC 与采集器',
  storage: '存储状态',
  selectedRootLabel: '当前工作区路径',
  run: '运行模式',
  user: '当前用户',
  privilegeLabel: '运行权限',
  vaultLabel: '保险库加密',
  vaultEncrypted: '已启用加密',
  vaultUnencrypted: '未加密工作区',
  vaultLocked: '已锁定',
  vaultUnlocked: '已解锁',
  vaultLockAction: '立即锁定',
  vaultUnlockAction: '解锁保险库',
  vaultPasswordPrompt: '输入保险库解密口令',
  pluginsEmpty: '未读取到插件状态报告。',
  serviceDown: '后台服务未连接或未配置。',
  officialGui: '内置官方默认界面（兼具恢复界面职责）',
  recovery: '受保护的内置恢复外壳。',
  onboardingTitle: '开始使用 WinStrata',
  onboardingBody: '选择本机存储位置和监测范围。',
  onboardingProgress: '进度',
  locationLabel: '存储根目录（绝对路径）',
  locationHint: '例如：D:\\WinStrataData —— 必须位于真实存在且可访问的目录中。',
  languageSelectStepTitle: '第 1 步：选择界面语言与数据存储位置',
  languageSelectStepBody: '请先确认简体中文或英文界面，然后输入要使用的工作区目录路径。',
  useLocation: '使用此存储位置',
  skipLanguage: '使用此目录并跟随系统语言',
  skipStep: '跳过此步',
  pluginsBody: '勾选需要的插件，之后可以在插件中心随时调整。',
  pluginsNext: '保存选择并继续',
  quickTitle: '快速设置',
  quickDetail: '选择数据保存位置和要监测的文件夹。快速开始会启用性能、健康和预算监测，不开启自动启动、网络发现或脚本。',
  quickDefaults: '数据默认在本机长期保存。如需加密或调整其他选项，请在首次记录前选择自定义设置。',
  quickAction: '快速开始监控',
  quickScope: '要监测的文件夹',
  advancedSetup: '自定义设置',
  browse: '选择文件夹',
  pluginsSwitch: '勾选即可启用，取消勾选即可停用。实时监控期间立即生效，停止时会在下次监控时生效。',
  pluginFileBusy: '设置文件正被占用。请等文件解除占用，核对当前选择后再试一次。',
  samplerNote: '仅实时查看成功采样次数和来源状态。暂停此插件时，其他插件继续运行。',
  processSamplerNote: '仅实时查看。成功次数包含进程列表检查。Windows 按需读取线程和模块详情。暂停此插件不影响其他插件。',
  samplerCount: '采样次数',
  samplerPause: '暂停此插件',
  samplerResume: '恢复此插件',
  samplerLive: '正在采集，每两秒刷新一次计数。',
  samplerPaused: '已暂停。恢复后继续本次采集。',
  samplerLimited: '部分项目无法读取，计数包含不完整采样。',
  samplerRetry: '请核对监测范围和访问权限，关闭再开启此插件后重试。',
  pluginUnavailable: '此页暂无实时开关',
  pluginNeeded: '缺少权限',
  pluginSession: '规则在本次监控期间生效。',
  scriptMissing: '当前缺少解释器，仍可编辑脚本。',
  pluginsScope: '设置监测范围',
  pluginsScopeMissingPrefix: '缺少前置范围：',
  pluginsScopeNeedRoots: '监视目录',
  pluginsScopeNeedInterfaces: '网卡名称',
  pluginsScopeNeedProcess: '进程监视或进程名称',
  pluginsScopeGoSettings: '前往设置配置',
  pluginsSummarySelectable: '可选官方插件',
  pluginsSummaryRunning: '运行中',
  pluginsSummaryScope: '待配范围',
  pluginsSummaryDisabled: '未启用',
  pluginsSummaryRescueOff: 'StrataRescue 默认关闭。',
  pluginsSummaryRescueOn: 'StrataRescue 已手动开启。',
  pluginReload: '热重载',
  pluginReloading: '正在热重载…',
  pluginReloadSuccess: '已完成热重载',
  pluginReloadFailed: '热重载失败',
  pluginReloadInProcess: '进程内',
  pluginsActive: '已启用',
  pluginsOff: '未启用',
  rescue: 'StrataRescue（救援通道）',
  rescueBody: '救援模块不参与批量启用，除非在此单独开启否则始终保持关闭。',
  rescueWarning: 'StrataRescue 属于高敏受限通道，必须在受信任宿主中单独授权。',
  scopeTitle: '采集与监视范围',
  scopeBody: '只有列入以下范围的目录、文件类型、进程、软件、注册表键和网络接口才允许被记录。',
  rootsLabel: '监视目录（每行一个绝对路径）',
  typesLabel: '文件扩展名（每行一个，如 txt，留空表示全部类型）',
  processesLabel: '进程名称过滤',
  softwareLabel: '软件名称过滤',
  registryLabel: '当前用户注册表键 (HKCU)',
  interfacesLabel: '网卡名称（每行一个）',
  watchProcesses: '监视上述选定目录下的进程活动',
  saveScope: '保存范围设置',
  retentionLabel: '数据保留天数',
  retentionBody: '留空代表无限期保留。',
  bootLabel: '系统登录时自动启动',
  encryptionLabel: '启用工作区加密',
  encryptionBody: '请在写入记录前决定是否加密。请妥善保管口令，重新打开工作区时需要用它解锁。',
  encryptionPassword: '设置加密口令',
  autoLock: '自动锁定秒数（填 0 表示保持解锁）',
  mcpLabel: '启用本地 MCP 接入 (StrataMCP)',
  baselineTitle: '建立初始基线快照',
  baselineBody: '仅扫描已选定范围内的文件元数据并标记为 reconstructed；软件、注册表、服务与驱动不会在此全盘扫描。',
  buildBaseline: '建立所选范围基线',
  modeTitle: '采集模式切换与控制',
  modeBody: '切换到历史或停止会主动落盘并记录明确缺口；仅当本会话订阅过内核驱动时才会请求卸载。暂停保留上下文。',
  live: '实时监控',
  history: '历史回放',
  pause: '暂停采集',
  resume: '恢复采集',
  stopCollection: '停止监控',
  paused: '已暂停',
  stopped: '已停止',
  collectors: '采集器状态',
  drivers: '驱动状态',
  markers: '模式切换与缺口记录',
  emptyMarkers: '暂未产生模式切换或缺口标记。',
  noLossButton: '丢失、故障与暂停缺口均与真实状态严格区分记录。',
  step: '当前步骤',
  markerSequence: '序号',
  markerActivity: '动作',
  markerReason: '原因',
  markerReleaseDrivers: '是否释放驱动',
  pluginsSearch: '按插件 ID、名称或计划号筛选…',
  pluginsFilterAll: '全部（救援插件单列）',
  pluginsFilterImplemented: '已落地实现',
  pluginsFilterPlanned: '待后续计划实现',
  pluginsFilterOptedIn: '已勾选',
  pluginsColId: '插件标识',
  pluginsColName: '名称',
  pluginsColPlan: '计划',
  pluginsColState: '可用状态',
  pluginsColPhase: '运行阶段',
  pluginsColOptIn: '启用',
  pluginsColGrants: '权限状态',
  pluginsColPage: '专属页面',
  pluginsOpenPage: '进入',
  pluginsCountTotal: '官方插件总数',
  pluginsCountImplemented: '可观测 / 已存在',
  pluginsCountRunning: '运行 / 暂停中',
  pluginsCountOptedIn: '已勾选',
  pluginsCatalogChartTitle: '官方 25 插件就绪分布',
  pluginsCatalogChartHint: '基于 PluginHost::list() 实时统计',
  activityTitle: '系统与活动监测总览',
  activityBody: '汇总进程树、系统服务与驱动、启动项、文件变更追溯、注册表与环境变量采集器状态及当前监视范围。',
  activityScopeTitle: '当前生效范围矩阵',
  activityCollectorsTitle: '已落地系统采集器 (PR 018–023)',
  activityExportCsv: '导出 CSV',
  activityExportJson: '导出 JSON',
  startupTitle: '本次桌面启动',
  startupTree: '桌面及子进程',
  startupCount: '采样进程数',
  startupMissed: '缺测分支',
  startupService: '已连接的服务',
  startupScope: '驻留内存合计可能重复计算共享页。服务单列。CPU 用时和读写量从各进程启动时算起。横线代表未获取。',
  startupBody: '首次读取本地状态时采样。第一行显示桌面宿主，读写为逻辑传输量。',
  startupLatency: '到首次状态用时',
  startupCpu: 'CPU 用时',
  startupRss: '驻留内存',
  startupPeak: '峰值驻留内存',
  startupIo: '读取 / 写入',
  startupSaved: '已保存到本地 logs/desktop-startup.log',
  startupPending: '目录可用后自动保存，目前仅保存在内存中。',
  startupFailed: '本次记录保存失败，请检查目录权限和可用空间。',
  telemetryTitle: '性能脉搏、自检诊断与资源预算',
  telemetryBody: '查看硬件/系统遥测 (strata.pulse)、Core 总线与调度器自检计数 (strata.health) 及资源限额调节 (strata.budget)。',
  telemetryHealthAction: '查询健康诊断快照',
  telemetryBudgetAction: '按现有预算评估',
  telemetryIdleHint: '在插件中心勾选所需插件，再从仪表盘开始实时监控。',
  telemetryKey: '指标键',
  telemetryValue: '观测值',
  networkTitle: '网络监测与抓包策略 (StrataNet)',
  networkBody: '查看接口活动、路由摘要、抓包保留策略和发现状态。查看状态不会启动网络扫描。',
  networkObserve: '刷新网络快照',
  networkTopology: '查询拓扑状态',
  networkPolicy: '查看抓包留存策略',
  networkDiscover: '查看发现状态',
  networkIdleHint: '在设置中保存网卡名称，在插件中心勾选 StrataNet，再开始实时监控。',
  disksTitle: '磁盘健康、SMART 与写入归因 (StrataDisk)',
  disksBody: '查看物理磁盘健康度、NVMe/ATA SMART 指标、逻辑卷空间、进程 I/O 排行及 WinStrata 自身与外部写入区分。',
  disksObserve: '刷新磁盘与卷信息',
  disksSmart: '查询 SMART 健康',
  disksIo: '查询进程 I/O 归因',
  disksBudget: '查询磁盘预算状态',
  volumeCount: '逻辑卷数量',
  freeSpace: '可用空间',
  totalSpace: '总容量',
  volumeMount: '挂载点',
  volumeFs: '文件系统',
  disksIdleHint: '在插件中心勾选 StrataDisk，再开始实时监控。无法读取的 SMART 指标留空。',
  disksChartTitle: '逻辑卷空间使用分布',
  filtersTitle: 'StrataFilter 过滤规则',
  filtersBody: '为正在运行的过滤器配置包含/排除规则并读取真实过滤计数；插件空闲时不会越权启用，且抑制自写事件。',
  filtersField: '匹配字段',
  filtersValue: '规则值',
  filtersSave: '下发保存规则',
  filtersShow: '刷新过滤计数',
  filtersIdle: '过滤器未运行',
  filtersInclude: '包含 (Include)',
  filtersExclude: '排除 (Exclude)',
  filtersKept: '已保留事件',
  filtersAvoided: '已过滤规避',
  filtersOverhead: '自写抑制/开销',
  scriptsTitle: 'StrataScript 脚本工作台',
  scriptsBody: '支持 Python / JavaScript / TypeScript 三语脚本编辑、语法诊断、词法高亮与补全；官方内置预设保持为空。',
  scriptsSource: '脚本源码',
  scriptsName: '脚本名称',
  scriptsPrefix: '补全前缀',
  scriptsCheck: '检查预设状态',
  scriptsDiagnose: '语法诊断',
  scriptsHighlight: '高亮分析',
  scriptsComplete: '触发补全',
  scriptsSave: '保存源码',
  scriptsIdle: '工作台未运行',
  scriptsNew: '新建脚本',
  scriptsEnable: '启用脚本',
  scriptsDisable: '禁用脚本',
  scriptsRun: '运行',
  scriptsDebug: '开始调试',
  scriptsLine: '断点行号',
  scriptsStep: '单步',
  scriptsContinue: '继续调试',
  scriptsStop: '结束调试',
  scriptsTrigger: '手动触发一次',
  scriptsInstructions: '保存并启用脚本后即可运行。编辑前请先禁用。',
  scriptsSaved: '已保存',
  scriptsOutput: '输出',
  scriptsFailed: '操作未完成，请检查脚本、工作区和运行环境。',
  scriptsMissing: '已配置的 Python 或 Node.js 运行环境不可用。',
  pluginInstructions: '请在插件中心启用此插件，并在仪表盘开始实时监控。',
  setupContinue: '保存并继续',
  setupLater: '后续版本开放',
  scriptsPresets: '预设数',
  tagsTitle: 'StrataTag 归因标记',
  tagsBody: '为事件、报文、文件或进程附带证据依据的人工标记；未被打标绝不代表系统将其判定为安全。',
  tagsSubject: '标记对象',
  tagsReason: '标记原因',
  tagsSource: '判定来源',
  tagsConfidence: '置信度',
  tagsEvidence: '支撑证据',
  tagsPacket: '报文编号（仅对象类型为 packet 时填写）',
  tagsKind: '对象类型',
  tagsAttribution: '归因依据',
  tagsApply: '提交标记',
  tagsIdle: 'StrataTag 未运行',
  tagsSafety: '安全结论: 无 (safety none)',
  storageTitle: 'StrataStorage 容量警戒与清理确认',
  storageBody: '配置捕获与日志告警阶梯阈值，审核清理提案并在受信任宿主完成二次确认；提案本身不会删除任何数据。',
  storageIdle: '尚未选择存储目录',
  storagePending: '有阈值待处理',
  storageQuiet: '容量正常',
  storagePlugin: '存储插件未运行',
  storageUsage: '当前用量（捕获 / 已保存日志）',
  storageArmed: '生效阈值（捕获 / 已保存日志）',
  storageCrossed: '已越过次数（捕获 / 已保存日志）',
  storageNext: '下次告警点（捕获 / 已保存日志）',
  storageProposal: '当前清理提案',
  storageDeletable: '可删除项',
  storageHeld: '受保护保留项',
  storageCaptureFirst: '捕获首次告警阈值（字节）',
  storageCaptureRepeat: '捕获重复告警步长（字节）',
  storageLogFirst: '日志首次告警阈值（字节）',
  storageLogRepeat: '日志重复告警步长（字节）',
  storageSave: '保存阈值策略',
  storageDeclineCapture: '暂不清理捕获',
  storageDeclineLogs: '暂不清理日志',
  storageRefresh: '刷新容量状态',
  storageSelection: '待评估对象 ID（英文逗号分隔）',
  storagePropose: '生成清理提案',
  storageConfirm: '确认执行删除',
  storageConfirmDialogTitle: '受信任宿主二次删除确认',
  storageConfirmDialogBody: '提案阶段不会删除任何文件。确认立即向受信任宿主提交最终删除指令吗？',
  storageCancel: '取消',
  storageChartTitle: '存储用量与生效阈值对比',
  yes: '是',
  no: '否',
  none: '无',
  loading: '加载中…',
  errorLabel: '错误',
  refresh: '刷新',
  honestStateNote: '真实宿主状态 —— 尚未进入当前版本实施的后续计划插件将明确标注待实现状态。',
  styleStudioTitle: '外观与开源组件槽位工坊',
  styleStudioSubtitle: '可对每一块 UI 自由挑选样式，即时切换 Win11 桌面透底 (Acrylic/Mica) 与内置壁纸，并全量选装 Amicro / Glasswork / UI Moments MIT 组件。',
  styleResetDefaults: '恢复已确认默认搭配',
  styleBackdropTitle: '窗口背景与桌面透底模式',
  styleBackdropDesktop: 'Win11 桌面透底 (Acrylic/Mica)',
  styleBackdropAurora: '应用内置柔光极光壁纸',
  styleTitlebarLabel: '无白边沉浸标题栏 (模块 1)',
  styleSidebarLabel: '左侧导航与折叠风格 (模块 2)',
  styleWhitePresetLabel: '白色圆角亚克力材质 (模块 3)',
  styleBlackPresetLabel: '黑色圆角亚克力材质 (模块 4)',
  styleGlassPresetLabel: '液态玻璃折射材质 (模块 5)',
  styleCardLabel: '卡片与指标容器 (模块 6)',
  styleTableLabel: '数据表格风格 (模块 7)',
  styleControlsLabel: '按钮与交互形状 (模块 8)',
  styleEntranceLabel: '页面入场微动效 (Amicro 全量)',
  styleHoverLabel: '卡片悬停物理反馈 (Amicro)',
  styleSwitchLabel: '开关控件风格 (InkSwitch / Switch)',
  styleConfirmLabel: '高危删除确认方式',
  styleLoaderLabel: '等待加载动效 (UI Moments 全套 18 款)',
  styleRadiusLabel: '全局圆角 (px)',
  styleBlurLabel: '磨砂模糊 (px)',
  styleOpacityLabel: '面板不透明度 (%)',
  winMinimize: '最小化',
  winMaximize: '最大化 / 还原',
  winClose: '关闭',
  storageHoldToConfirm: '长按确认删除',
  storageHoldConfirmed: '已提交确认',
  appArchiveNav: '应用档案与固定保护',
  appArchiveTitle: '按应用归档档案与共享文件',
  appArchiveSubtitle: '查看按严格身份边界折叠的应用多会话与时间窗分段、单次计费的共享 DLL 双向关系，以及两步预览确认的固定保护。',
  appArchiveSharedLink: '共享 DLL 归档',
  appArchiveTabApps: '应用档案',
  appArchiveTabShared: '共享文件与 DLL',
  appArchiveTabPins: '固定保护',
  appArchiveEmptyApps: '当前筛选条件下没有匹配的应用档案记录。',
  appArchiveEmptyShared: '当前筛选条件下没有匹配的共享文件或 DLL 记录。',
  appArchiveEmptyPins: '当前工作区暂无固定保护记录。',
  appArchiveSingleCountBadge: '全局仅计一次',
  appArchiveStaleDeleted: '已删除失效引用',
  pinAction: '固定保护',
  pinDialogTitle: '固定保护预览与确认',
  pinDialogSubtitle: '先执行纯只读预览核对影响范围与预计占用，再进行二次确认写入固定保护。',
  pinPreviewAction: '生成只读预览',
  pinConfirmAction: '确认创建固定保护',
  pinReleaseAction: '解除保护',
  pinReleaseConfirmTitle: '确认解除固定保护',
  pinReleaseConfirmBody: '解除操作仅将保护状态更新为已解除，绝不会删除任何历史记录。',
  pinNoticeNoRecover: '固定保护仅保护当前范围内仍存在的记录，不恢复已丢弃或仅实时未落盘的数据。',
  pinNoticeNoAuth: '固定保护不授予删除或抓包权限；解除或到期仅更新状态，不会触发任何自动删除。',
  pinNoticeAcknowledge: '我已核对上方只读影响预览，并确认了解上述两项边界说明。',
}

export function resolveLanguage(
  language: Language | null | undefined,
  systemLocale?: string | null,
): Language {
  if (language === 'zh-CN' || language === 'en') return language
  const candidate = systemLocale ?? (typeof navigator !== 'undefined' ? navigator.language : '')
  if (candidate && candidate.toLowerCase().startsWith('zh')) return 'zh-CN'
  return 'en'
}

export function copyFor(language: Language | null | undefined, systemLocale?: string | null): Copy {
  return resolveLanguage(language, systemLocale) === 'zh-CN' ? zh : en
}

export type TrayReleaseCopy = {
  title: string
  description: string
  backgroundNotice: string
  unsupportedNotice: string
  delayLabel: string
  defaultBadge: string
  stateLabel: string
  releaseCountLabel: string
  lastReleasedLabel: string
  neverReleased: string
  openSettings: string
  delays: Record<'immediate' | 0 | 60 | 300 | 900 | 1800, string>
  states: Record<'attached' | 'hidden_paused' | 'releasing' | 'released' | 'unavailable' | 'unsupported', string>
}

const trayReleaseEn: TrayReleaseCopy = {
  title: 'Auto-release UI memory when hidden to tray',
  description: 'Hiding pauses rendering. The window releases memory after 5 minutes by default. Edited pages stay open until you leave them. Finish any pending confirmations first.',
  backgroundNotice: 'Background monitoring and collection continue uninterrupted while the window is hidden or released.',
  unsupportedNotice: 'Automatic release is available on Windows only. This setting is read-only here.',
  delayLabel: 'Release delay',
  defaultBadge: 'Default: 5 min',
  stateLabel: 'WebView2 status',
  releaseCountLabel: 'Session releases',
  lastReleasedLabel: 'Last released',
  neverReleased: 'Not released yet',
  openSettings: 'Open Settings',
  delays: {
    immediate: 'Immediately',
    0: 'Keep in memory',
    60: '1 min',
    300: '5 min',
    900: '15 min',
    1800: '30 min',
  },
  states: {
    attached: 'Running',
    hidden_paused: 'Hidden (Paused)',
    releasing: 'Releasing',
    released: 'Released',
    unavailable: 'Unavailable',
    unsupported: 'Unsupported',
  },
}

const trayReleaseZh: TrayReleaseCopy = {
  title: '隐藏到托盘后自动释放界面内存',
  description: '收进托盘就停止绘制，默认 5 分钟后释放界面内存。有待确认操作时会保留页面。编辑过的页面会保留到你切换页面，请先保存。',
  backgroundNotice: '后台监控采集不受窗口释放影响，重新打开托盘窗口时会先校验锁定与权限状态再恢复页面。',
  unsupportedNotice: '自动释放界面内存仅适用于 Windows，在此平台上只能查看设置。',
  delayLabel: '自动释放延迟',
  defaultBadge: '默认 5 分钟',
  stateLabel: '当前 WebView2 状态',
  releaseCountLabel: '本次会话释放次数',
  lastReleasedLabel: '上次释放时间',
  neverReleased: '尚未释放',
  openSettings: '前往设置',
  delays: {
    immediate: '立即释放',
    0: '保留在内存中',
    60: '1 分钟',
    300: '5 分钟',
    900: '15 分钟',
    1800: '30 分钟',
  },
  states: {
    attached: '运行中',
    hidden_paused: '隐藏暂停',
    releasing: '释放中',
    released: '已释放',
    unavailable: '不可用',
    unsupported: '不支持',
  },
}

export function trayReleaseCopyFor(
  language: Language | null | undefined,
  systemLocale?: string | null,
): TrayReleaseCopy {
  return resolveLanguage(language, systemLocale) === 'zh-CN' ? trayReleaseZh : trayReleaseEn
}
