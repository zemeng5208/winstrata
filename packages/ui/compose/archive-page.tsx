import { Link } from '@tanstack/react-router'
import { useCallback, useRef, useState } from 'react'
import {
  ChevronDown,
  ChevronRight,
  Link2,
  Pin,
  PinOff,
  RefreshCw,
  Search,
  ShieldCheck,
} from 'lucide-react'
import { Alert, AlertDescription } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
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
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '../vendor/shadcn-admin/src/components/ui/tabs'
import { normalizeUiStyle, postCommand } from './api'
import {
  ARCHIVE_CONFIDENCES,
  ARCHIVE_DIRECTIONS,
  ARCHIVE_STATUSES,
  ARCHIVE_VERBS,
  PIN_MAX_PINS,
  archiveConfidenceLabel,
  archiveErrorMessage,
  archiveStatusLabel,
  buildAppDetailRequest,
  buildAppsListRequest,
  buildFileRelationsRequest,
  buildPinInspectRequest,
  buildPinListRequest,
  buildPinReleaseRequest,
  buildSharedFilesRequest,
  formatAppSummaryLines,
  formatArchiveBytes,
  formatArchiveTime,
  formatSharedSingleCountNote,
  localMinuteToNs,
  parseAppDetailResult,
  parseAppsListResult,
  parseArchiveReply,
  parseFileRelationsResult,
  parsePinInspectResult,
  parsePinListResult,
  parsePinReleaseResult,
  parseSharedFilesResult,
  type AppDetailResult,
  type AppsListResult,
  type ArchiveConfidence,
  type ArchiveStatus,
  type FileRelationsResult,
  type PinInspectResult,
  type PinRecord,
  type PinStoreView,
  type SharedFilesResult,
} from './archive-query'
import { copyFor, resolveLanguage } from './copy'
import { PinPreviewDialog } from './pin-preview-dialog'
import { cardSurface, useHost, usePrivateView, useRefreshState } from './shell'

export function AppArchivePage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const ready = state.storage === 'ready' && state.protection?.locked === false
  const identity = JSON.stringify([
    state.user,
    state.selectedRoot,
    state.onboarding.scope,
    state.run,
    state.protection?.encrypted,
    state.protection?.autoLockSecs,
  ])

  return (
    <section className='flex flex-col gap-3 min-w-0'>
      <div className='ws-page-head glass ws-card-glass' data-kind={card.kind}>
        <div className='min-w-0'>
          <h1 className='text-lg font-bold tracking-tight'>{copy.appArchiveTitle}</h1>
          <p className='text-xs text-muted-foreground mt-0.5'>{copy.appArchiveSubtitle}</p>
        </div>
        <Button size='sm' variant='outline' asChild>
          <Link to='/settings'>{copy.settings}</Link>
        </Button>
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Button size='sm' variant='outline' asChild>
          <Link to='/history' activeOptions={{ exact: true }}>
            {zh ? '对象与事件' : 'Objects and events'}
          </Link>
        </Button>
        <Button size='sm' variant='outline' asChild>
          <Link to='/history/pulse'>{zh ? '性能读数' : 'Performance readings'}</Link>
        </Button>
        <Button size='sm' variant='default' asChild>
          <Link to='/history/apps'>{copy.appArchiveNav}</Link>
        </Button>
      </div>

      {ready ? (
        <AppArchiveWorkspace key={identity} zh={zh} />
      ) : (
        <Alert>
          <AlertDescription>
            <Link to='/settings' className='underline'>
              {state.protection?.locked
                ? copy.unlockFirst
                : zh
                  ? '请在设置中选择可用的存储目录。当前页面不会创建任何文件。'
                  : 'Select an available storage folder in Settings. No files are created while idle.'}
            </Link>
          </AlertDescription>
        </Alert>
      )}
    </section>
  )
}

function StatusBadge({ status, zh }: { status: ArchiveStatus; zh: boolean }) {
  const variant = status === 'gap' ? 'destructive' : status === 'pending' ? 'outline' : 'secondary'
  return <Badge variant={variant}>{archiveStatusLabel(status, zh)}</Badge>
}

function ConfidenceBadge({ confidence, zh }: { confidence: ArchiveConfidence; zh: boolean }) {
  const variant = confidence === 'observed' ? 'secondary' : 'outline'
  return <Badge variant={variant}>{archiveConfidenceLabel(confidence, zh)}</Badge>
}

function AppArchiveWorkspace({ zh }: { zh: boolean }) {
  const state = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(state.language, state.systemLocale)
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))

  const [tab, setTab] = useState('apps')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')

  // Tab 1: App archives
  const [appText, setAppText] = useState('')
  const [appConfidence, setAppConfidence] = useState('all')
  const [appStatus, setAppStatus] = useState('all')
  const [appFrom, setAppFrom] = useState('')
  const [appThrough, setAppThrough] = useState('')
  const [appsPage, setAppsPage] = useState<AppsListResult | null>(null)
  const [expandedAppId, setExpandedAppId] = useState<string | null>(null)
  const [appDetail, setAppDetail] = useState<AppDetailResult | null>(null)

  // Tab 2: Shared files & DLLs
  const [sharedText, setSharedText] = useState('')
  const [sharedOnly, setSharedOnly] = useState(true)
  const [includeDeleted, setIncludeDeleted] = useState(true)
  const [sharedPage, setSharedPage] = useState<SharedFilesResult | null>(null)
  const [relDirection, setRelDirection] = useState('both')
  const [relVerb, setRelVerb] = useState('all')
  const [relIncludeStale, setRelIncludeStale] = useState(true)
  const [fileRelations, setFileRelations] = useState<FileRelationsResult | null>(null)

  // Tab 3: Pin protection
  const [pinStore, setPinStore] = useState<PinStoreView | null>(null)
  const [inspectId, setInspectId] = useState('')
  const [inspectResult, setInspectResult] = useState<PinInspectResult | null>(null)
  const [releaseTarget, setReleaseTarget] = useState<PinRecord | null>(null)

  const activeTask = useRef<AbortController | null>(null)

  const cancel = useCallback(() => {
    activeTask.current?.abort()
    activeTask.current = null
  }, [])

  const reset = useCallback(() => {
    cancel()
    setBusy(false)
    setError('')
    setNotice('')
    setAppText('')
    setAppFrom('')
    setAppThrough('')
    setAppsPage(null)
    setExpandedAppId(null)
    setAppDetail(null)
    setSharedText('')
    setSharedPage(null)
    setFileRelations(null)
    setPinStore(null)
    setInspectId('')
    setInspectResult(null)
    setReleaseTarget(null)
  }, [cancel])

  usePrivateView(reset, cancel)

  async function callArchive<T>(
    request: Record<string, unknown>,
    parser: (raw: unknown) => T | null,
    onSuccess: (value: T) => void,
  ) {
    cancel()
    const task = new AbortController()
    activeTask.current = task
    setBusy(true)
    setError('')
    setNotice('')
    try {
      const raw = await postCommand<unknown>({ command: 'archive-v1', request }, task.signal)
      if (task.signal.aborted) return
      const parsed = raw.ok
        ? parseArchiveReply(raw.data, parser)
        : { ok: false as const, code: raw.error ?? 'unavailable' }
      if (!parsed.ok) {
        setError(archiveErrorMessage(parsed.code, zh, parsed.current_revision))
        if (parsed.code === 'locked' || parsed.code === 'unavailable') {
          reset()
          void refresh()
        }
        return
      }
      onSuccess(parsed.result)
    } finally {
      if (activeTask.current === task) {
        activeTask.current = null
        setBusy(false)
      }
    }
  }

  function queryApps(cursor?: string | null) {
    const minNs = localMinuteToNs(appFrom, false)
    const maxNs = localMinuteToNs(appThrough, true)
    if (minNs === undefined || maxNs === undefined) {
      setError(archiveErrorMessage('range', zh))
      return
    }
    const built = buildAppsListRequest({
      text: appText,
      confidence: appConfidence === 'all' ? undefined : appConfidence,
      status: appStatus === 'all' ? undefined : appStatus,
      min_unix_ns: minNs,
      max_unix_ns: maxNs,
      cursor,
      limit: 24,
    })
    if (!built.ok) {
      setError(archiveErrorMessage(built.code, zh))
      return
    }
    void callArchive(built.request, parseAppsListResult, (result) => {
      setAppsPage(result)
      setExpandedAppId(null)
      setAppDetail(null)
    })
  }

  function openAppDetail(appId: string, sessionsCursor?: string | null) {
    if (!sessionsCursor && expandedAppId === appId && appDetail?.profile.app_id === appId) {
      setExpandedAppId(null)
      setAppDetail(null)
      return
    }
    const built = buildAppDetailRequest({
      app_id: appId,
      sessions_cursor: sessionsCursor,
      sessions_limit: 20,
      facts_limit: 20,
    })
    if (!built.ok) {
      setError(archiveErrorMessage(built.code, zh))
      return
    }
    void callArchive(built.request, parseAppDetailResult, (result) => {
      setExpandedAppId(appId)
      setAppDetail(result)
    })
  }

  function querySharedFiles(cursor?: string | null) {
    const built = buildSharedFilesRequest({
      text: sharedText,
      shared_only: sharedOnly,
      include_deleted: includeDeleted,
      cursor,
      limit: 24,
    })
    if (!built.ok) {
      setError(archiveErrorMessage(built.code, zh))
      return
    }
    void callArchive(built.request, parseSharedFilesResult, (result) => {
      setSharedPage(result)
    })
  }

  function queryFileRelations(fileObjId: string, cursor?: string | null) {
    const built = buildFileRelationsRequest({
      file_obj_id: fileObjId,
      direction: relDirection,
      verb: relVerb === 'all' ? undefined : relVerb,
      include_stale: relIncludeStale,
      cursor,
      limit: 24,
    })
    if (!built.ok) {
      setError(archiveErrorMessage(built.code, zh))
      return
    }
    setTab('shared')
    void callArchive(built.request, parseFileRelationsResult, (result) => {
      setFileRelations(result)
    })
  }

  function queryPins() {
    const built = buildPinListRequest()
    if (!built.ok) return
    void callArchive(built.request, parsePinListResult, setPinStore)
  }

  function inspectPinRecord() {
    const built = buildPinInspectRequest({ record_id: inspectId })
    if (!built.ok) {
      setError(archiveErrorMessage(built.code, zh))
      return
    }
    void callArchive(built.request, parsePinInspectResult, setInspectResult)
  }

  function confirmReleasePin() {
    if (!releaseTarget || !pinStore) return
    const built = buildPinReleaseRequest({
      expected_revision: pinStore.revision,
      pin_id: releaseTarget.pin_id,
    })
    if (!built.ok) {
      setError(archiveErrorMessage(built.code, zh))
      return
    }
    const targetId = releaseTarget.pin_id
    setReleaseTarget(null)
    void callArchive(built.request, parsePinReleaseResult, (result) => {
      setPinStore(result.store)
      setNotice(
        zh
          ? `已解除固定保护 ${targetId}（仅更新保护状态，删除历史记录数：${result.deleted_history_records}）。`
          : `Released pin ${targetId} (status updated only; deleted history records: ${result.deleted_history_records}).`,
      )
    })
  }

  const cell = 'whitespace-normal break-all align-top'

  return (
    <div className='flex flex-col gap-3 min-w-0'>
      {error ? (
        <Alert variant='destructive'>
          <AlertDescription role='alert' className='break-words'>
            {error}
          </AlertDescription>
        </Alert>
      ) : null}
      {notice ? (
        <Alert>
          <AlertDescription role='status' className='break-words'>
            {notice}
          </AlertDescription>
        </Alert>
      ) : null}

      <Tabs value={tab} onValueChange={setTab} className='min-w-0'>
        <TabsList className='flex flex-wrap h-auto gap-1'>
          <TabsTrigger value='apps'>{copy.appArchiveTabApps}</TabsTrigger>
          <TabsTrigger value='shared'>{copy.appArchiveTabShared}</TabsTrigger>
          <TabsTrigger value='pins'>{copy.appArchiveTabPins}</TabsTrigger>
        </TabsList>

        <TabsContent value='apps' className='flex flex-col gap-3 min-w-0'>
          <Card className={card.className} data-kind={card.kind}>
            <CardContent className='pt-4'>
              <form
                className='flex flex-col gap-3'
                onSubmit={(e) => {
                  e.preventDefault()
                  queryApps()
                }}
              >
                <div className='flex flex-wrap items-end gap-2'>
                  <div className='min-w-0 flex-1 basis-48 grid gap-1.5'>
                    <Label htmlFor='archive-app-text'>{zh ? '应用名称、包标识或路径' : 'App name, package ID, or path'}</Label>
                    <Input
                      id='archive-app-text'
                      type='search'
                      disabled={busy}
                      autoComplete='off'
                      value={appText}
                      placeholder={zh ? '留空列出当前范围全部应用档案' : 'Leave blank to browse all in-scope app archives'}
                      onChange={(e) => setAppText(e.target.value)}
                    />
                  </div>
                  <Button size='sm' type='submit' disabled={busy}>
                    {appsPage ? <RefreshCw className='size-3.5' /> : <Search className='size-3.5' />}
                    {appsPage ? copy.refresh : zh ? '读取档案' : 'Load archives'}
                  </Button>
                  <Button
                    size='sm'
                    type='button'
                    variant='outline'
                    disabled={busy}
                    onClick={() => {
                      setAppText('')
                      setAppConfidence('all')
                      setAppStatus('all')
                      setAppFrom('')
                      setAppThrough('')
                      setAppsPage(null)
                      setExpandedAppId(null)
                      setAppDetail(null)
                      setError('')
                    }}
                  >
                    {zh ? '清空' : 'Clear'}
                  </Button>
                </div>

                <div className='grid grid-cols-1 gap-3 lg:grid-cols-2 2xl:grid-cols-4'>
                  <div className='grid gap-1.5 min-w-0'>
                    <Label htmlFor='archive-app-confidence'>{zh ? '身份置信度' : 'Identity confidence'}</Label>
                    <Select value={appConfidence} disabled={busy} onValueChange={setAppConfidence}>
                      <SelectTrigger id='archive-app-confidence' className='w-full'>
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value='all'>{zh ? '全部' : 'All'}</SelectItem>
                        {ARCHIVE_CONFIDENCES.map((c) => (
                          <SelectItem key={c} value={c}>
                            {archiveConfidenceLabel(c, zh)}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </div>
                  <div className='grid gap-1.5 min-w-0'>
                    <Label htmlFor='archive-app-status'>{zh ? '记录状态' : 'Record status'}</Label>
                    <Select value={appStatus} disabled={busy} onValueChange={setAppStatus}>
                      <SelectTrigger id='archive-app-status' className='w-full'>
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value='all'>{zh ? '全部' : 'All'}</SelectItem>
                        {ARCHIVE_STATUSES.map((s) => (
                          <SelectItem key={s} value={s}>
                            {archiveStatusLabel(s, zh)}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </div>
                  <div className='grid gap-1.5 min-w-0'>
                    <Label htmlFor='archive-app-from'>{zh ? '起始时间' : 'From'}</Label>
                    <Input id='archive-app-from' type='datetime-local' disabled={busy} value={appFrom} onChange={(e) => setAppFrom(e.target.value)} />
                  </div>
                  <div className='grid gap-1.5 min-w-0'>
                    <Label htmlFor='archive-app-through'>{zh ? '结束时间' : 'Through'}</Label>
                    <Input id='archive-app-through' type='datetime-local' disabled={busy} value={appThrough} onChange={(e) => setAppThrough(e.target.value)} />
                  </div>
                </div>
              </form>
            </CardContent>
          </Card>

          {appDetail && !(appsPage?.apps.some((a) => a.app_id === appDetail.profile.app_id)) ? (
            <Card className={card.className} data-kind={card.kind}>
              <CardHeader className='pb-2'>
                <div className='flex flex-wrap items-start justify-between gap-2 min-w-0'>
                  <div className='min-w-0 flex-1'>
                    <div className='flex flex-wrap items-center gap-2'>
                      <CardTitle className='text-base break-all'>{appDetail.profile.name}</CardTitle>
                      <StatusBadge status={appDetail.profile.status} zh={zh} />
                      <ConfidenceBadge confidence={appDetail.profile.identity_confidence} zh={zh} />
                    </div>
                    <CardDescription className='ws-mono text-xs break-all mt-1'>
                      {appDetail.profile.app_id}
                    </CardDescription>
                  </div>
                  <div className='flex flex-wrap items-center gap-2 shrink-0'>
                    <Button
                      type='button'
                      size='sm'
                      variant='outline'
                      disabled={busy}
                      onClick={() => {
                        setExpandedAppId(null)
                        setAppDetail(null)
                      }}
                    >
                      {zh ? '关闭详情' : 'Close'}
                    </Button>
                    <PinPreviewDialog
                      rootId={appDetail.profile.app_id}
                      rootLabel={appDetail.profile.name}
                      rootKind='app-archive'
                      disabled={busy}
                      onCreated={(created) => setPinStore(created.store)}
                    />
                  </div>
                </div>
              </CardHeader>
              <CardContent className='text-xs min-w-0'>
                <AppDetailBody
                  detail={appDetail}
                  zh={zh}
                  busy={busy}
                  cell={cell}
                  staleLabel={copy.appArchiveStaleDeleted}
                  onNextSessions={(cursor) => openAppDetail(appDetail.profile.app_id, cursor)}
                  onReverseLookup={(fileId) => queryFileRelations(fileId)}
                />
              </CardContent>
            </Card>
          ) : null}

          {appsPage ? (
            <>
              <Card className={card.className} data-kind={card.kind}>
                <CardContent className='pt-4 flex flex-col gap-2 text-xs'>
                  <div className='flex flex-wrap items-center justify-between gap-2'>
                    <span className='ws-mono text-muted-foreground break-all'>
                      {zh ? '提交' : 'Commit'} {appsPage.commit} · {appsPage.apps.length}{' '}
                      {zh ? '个应用档案' : 'app archives'}
                    </span>
                    <div className='flex flex-wrap gap-1.5'>
                      {appsPage.pending_included ? (
                        <Badge variant='outline'>
                          {zh ? `含待提交缓冲 ${appsPage.pending_count}` : `Pending included: ${appsPage.pending_count}`}
                        </Badge>
                      ) : null}
                      {appsPage.unauthorized_excluded > 0 ? (
                        <Badge variant='outline'>
                          {zh ? `已排除范围外 ${appsPage.unauthorized_excluded}` : `Excluded out-of-scope: ${appsPage.unauthorized_excluded}`}
                        </Badge>
                      ) : null}
                    </div>
                  </div>
                  <p className='text-muted-foreground'>
                    {formatSharedSingleCountNote(
                      appsPage.global_shared_file_count,
                      appsPage.global_shared_logical_bytes,
                      appsPage.global_shared_actual_bytes,
                      zh,
                    )}
                  </p>
                </CardContent>
              </Card>

              {appsPage.apps.length === 0 ? (
                <p role='status' className='text-sm text-muted-foreground'>
                  {copy.appArchiveEmptyApps}
                </p>
              ) : (
                <div className='flex flex-col gap-2 min-w-0'>
                  {appsPage.apps.map((app) => {
                    const [line1, line2] = formatAppSummaryLines(app, zh)
                    const isExpanded = expandedAppId === app.app_id && appDetail?.profile.app_id === app.app_id
                    return (
                      <Card key={app.app_id} className={card.className} data-kind={card.kind}>
                        <CardHeader className='pb-2'>
                          <div className='flex flex-wrap items-start justify-between gap-2 min-w-0'>
                            <div className='min-w-0 flex-1'>
                              <div className='flex flex-wrap items-center gap-2'>
                                <CardTitle className='text-base break-all'>{app.name}</CardTitle>
                                {app.latest_version ? (
                                  <Badge variant='outline' className='ws-mono'>
                                    v{app.latest_version}
                                  </Badge>
                                ) : null}
                                <StatusBadge status={app.status} zh={zh} />
                                <ConfidenceBadge confidence={app.identity_confidence} zh={zh} />
                                {app.pinned ? (
                                  <Badge variant='default'>
                                    <Pin className='size-3 mr-1' />
                                    {zh ? '已固定保护' : 'Pinned'}
                                  </Badge>
                                ) : null}
                              </div>
                              <CardDescription className='ws-mono text-xs break-all mt-1'>
                                {app.app_id}
                                {app.package_id ? ` · pkg:${app.package_id}` : ''}
                                {app.install_instance_id ? ` · inst:${app.install_instance_id}` : ''}
                              </CardDescription>
                            </div>
                            <div className='flex flex-wrap items-center gap-2 shrink-0'>
                              <Button
                                type='button'
                                size='sm'
                                variant='outline'
                                disabled={busy}
                                onClick={() => openAppDetail(app.app_id)}
                              >
                                {isExpanded ? <ChevronDown className='size-3.5' /> : <ChevronRight className='size-3.5' />}
                                {isExpanded ? (zh ? '收起明细' : 'Collapse') : zh ? '展开会话与分段' : 'Inspect sessions'}
                              </Button>
                              <PinPreviewDialog
                                rootId={app.app_id}
                                rootLabel={app.name}
                                rootKind='app-archive'
                                disabled={busy}
                                onCreated={(created) => {
                                  setPinStore(created.store)
                                  setNotice(
                                    zh ? `已为 ${app.name} 创建固定保护。` : `Created pin protection for ${app.name}.`,
                                  )
                                }}
                              />
                            </div>
                          </div>
                        </CardHeader>
                        <CardContent className='flex flex-col gap-2 text-xs min-w-0'>
                          <p className='break-words'>{line1}</p>
                          {line2 ? <p className='text-muted-foreground break-words'>{line2}</p> : null}
                          <div className='flex flex-wrap gap-x-4 gap-y-1 text-muted-foreground'>
                            <span className='ws-num'>
                              {zh ? '独占占用' : 'Exclusive'}: {formatArchiveBytes(app.exclusive_bytes)}
                            </span>
                            <span className='ws-num'>
                              {zh ? '共享引用' : 'Shared ref'}: {formatArchiveBytes(app.shared_referenced_bytes)} ({copy.appArchiveSingleCountBadge})
                            </span>
                            <span className='ws-num'>
                              {formatArchiveTime(app.first_seen_ns, zh)} – {formatArchiveTime(app.last_seen_ns, zh)}
                            </span>
                          </div>

                          {isExpanded && appDetail ? (
                            <div className='mt-2 border-t pt-3 min-w-0'>
                              <AppDetailBody
                                detail={appDetail}
                                zh={zh}
                                busy={busy}
                                cell={cell}
                                staleLabel={copy.appArchiveStaleDeleted}
                                onNextSessions={(cursor) => openAppDetail(app.app_id, cursor)}
                                onReverseLookup={(fileId) => queryFileRelations(fileId)}
                              />
                            </div>
                          ) : null}
                        </CardContent>
                      </Card>
                    )
                  })}
                  {appsPage.next_cursor ? (
                    <div className='flex justify-end'>
                      <Button size='sm' variant='outline' disabled={busy} onClick={() => queryApps(appsPage.next_cursor)}>
                        {zh ? '下一页应用档案' : 'Next archives page'}
                      </Button>
                    </div>
                  ) : null}
                </div>
              )}
            </>
          ) : (
            <p className='text-sm text-muted-foreground'>
              {zh ? '点击“读取档案”查看当前工作区按应用折叠的归档档案。' : 'Select Load archives to inspect folded per-app archives in this workspace.'}
            </p>
          )}
        </TabsContent>

        <TabsContent value='shared' className='flex flex-col gap-3 min-w-0'>
          <Card className={card.className} data-kind={card.kind}>
            <CardContent className='pt-4'>
              <form
                className='flex flex-col gap-3'
                onSubmit={(e) => {
                  e.preventDefault()
                  querySharedFiles()
                }}
              >
                <div className='flex flex-wrap items-end gap-2'>
                  <div className='min-w-0 flex-1 basis-48 grid gap-1.5'>
                    <Label htmlFor='archive-shared-text'>{zh ? '按共享 DLL / 文件路径筛选' : 'Filter by shared DLL or file path'}</Label>
                    <Input
                      id='archive-shared-text'
                      type='search'
                      disabled={busy}
                      autoComplete='off'
                      value={sharedText}
                      placeholder={zh ? '文件名、路径或运行时提示' : 'File name, path, or runtime hint'}
                      onChange={(e) => setSharedText(e.target.value)}
                    />
                  </div>
                  <Button size='sm' type='submit' disabled={busy}>
                    <Search className='size-3.5' />
                    {zh ? '查询共享文件' : 'Query shared files'}
                  </Button>
                </div>
                <div className='flex flex-wrap items-center gap-4 text-sm'>
                  <label className='flex items-center gap-2 cursor-pointer'>
                    <Checkbox checked={sharedOnly} disabled={busy} onCheckedChange={(c) => setSharedOnly(c === true)} />
                    <span>{zh ? '仅看多应用共享文件' : 'Shared by multiple apps only'}</span>
                  </label>
                  <label className='flex items-center gap-2 cursor-pointer'>
                    <Checkbox checked={includeDeleted} disabled={busy} onCheckedChange={(c) => setIncludeDeleted(c === true)} />
                    <span>{zh ? '保留已删除的历史失效引用' : 'Include deleted stale historical references'}</span>
                  </label>
                </div>
              </form>
            </CardContent>
          </Card>

          {sharedPage ? (
            <>
              <Card className={card.className} data-kind={card.kind}>
                <CardContent className='pt-4 flex flex-col gap-1 text-xs'>
                  <div className='font-medium'>
                    {formatSharedSingleCountNote(
                      sharedPage.global_shared_file_count,
                      sharedPage.global_shared_logical_bytes,
                      sharedPage.global_shared_actual_bytes,
                      zh,
                    )}
                  </div>
                  <div className='ws-mono text-muted-foreground'>
                    {zh ? '提交' : 'Commit'} {sharedPage.commit}
                    {sharedPage.unauthorized_excluded > 0
                      ? ` · ${zh ? '排除范围外' : 'Excluded out-of-scope'} ${sharedPage.unauthorized_excluded}`
                      : ''}
                  </div>
                </CardContent>
              </Card>

              {sharedPage.files.length === 0 ? (
                <p role='status' className='text-sm text-muted-foreground'>
                  {copy.appArchiveEmptyShared}
                </p>
              ) : (
                <Card className={card.className} data-kind={card.kind}>
                  <CardContent className='pt-4'>
                    <Table className='w-full table-fixed'>
                      <TableHeader>
                        <TableRow>
                          <TableHead className={cell}>{zh ? '共享文件与物理身份' : 'Shared file & identity'}</TableHead>
                          <TableHead className={cell}>{zh ? '单次占用与引用数' : 'Single-counted size & refs'}</TableHead>
                          <TableHead className={cell}>{zh ? '状态与反查' : 'State & reverse lookup'}</TableHead>
                        </TableRow>
                      </TableHeader>
                      <TableBody>
                        {sharedPage.files.map((item) => (
                          <TableRow key={item.file_obj_id}>
                            <TableCell className={cell}>
                              <div className='font-medium'>{item.path}</div>
                              {item.path_aliases.length > 0 ? (
                                <div className='text-xs text-muted-foreground'>
                                  {zh ? '别名' : 'Aliases'}: {item.path_aliases.join(' · ')}
                                </div>
                              ) : null}
                              <div className='ws-mono text-xs text-muted-foreground'>
                                vol:{item.volume_serial} · id:{item.file_id_128.slice(0, 12)}… · gen {item.lifecycle_gen}
                              </div>
                              {item.runtime_hint ? (
                                <div className='text-xs text-muted-foreground'>{item.runtime_hint}</div>
                              ) : null}
                            </TableCell>
                            <TableCell className={cell}>
                              <div className='ws-num font-medium'>{formatArchiveBytes(item.logical_bytes)}</div>
                              <div className='text-xs text-muted-foreground'>
                                {zh ? '实际' : 'Actual'}: {formatArchiveBytes(item.actual_bytes)}
                              </div>
                              <div className='text-xs text-muted-foreground mt-1'>
                                {zh
                                  ? `${item.app_count} 应用（活跃 ${item.active_ref_count} / 失效 ${item.stale_ref_count}）`
                                  : `${item.app_count} apps (${item.active_ref_count} active / ${item.stale_ref_count} stale)`}
                              </div>
                            </TableCell>
                            <TableCell className={cell}>
                              <div className='flex flex-wrap gap-1 mb-2'>
                                <StatusBadge status={item.status} zh={zh} />
                                {item.file_state === 'deleted' ? (
                                  <Badge variant='destructive'>{copy.appArchiveStaleDeleted}</Badge>
                                ) : (
                                  <Badge variant='outline'>{item.file_state}</Badge>
                                )}
                                {item.pinned ? <Badge variant='default'>{zh ? '已固定' : 'Pinned'}</Badge> : null}
                              </div>
                              <div className='flex flex-wrap gap-1.5'>
                                <Button
                                  type='button'
                                  size='sm'
                                  variant='outline'
                                  disabled={busy}
                                  onClick={() => queryFileRelations(item.file_obj_id)}
                                >
                                  <Link2 className='size-3.5' />
                                  {zh ? '反查应用' : 'Reverse lookup'}
                                </Button>
                                <PinPreviewDialog
                                  rootId={item.file_obj_id}
                                  rootLabel={item.path}
                                  rootKind='shared-file'
                                  disabled={busy}
                                  onCreated={(created) => setPinStore(created.store)}
                                />
                              </div>
                            </TableCell>
                          </TableRow>
                        ))}
                      </TableBody>
                    </Table>
                    {sharedPage.next_cursor ? (
                      <div className='flex justify-end mt-3'>
                        <Button size='sm' variant='outline' disabled={busy} onClick={() => querySharedFiles(sharedPage.next_cursor)}>
                          {zh ? '下一页共享文件' : 'Next shared files page'}
                        </Button>
                      </div>
                    ) : null}
                  </CardContent>
                </Card>
              )}
            </>
          ) : null}

          {fileRelations ? (
            <Card className={card.className} data-kind={card.kind}>
              <CardHeader>
                <CardTitle className='text-base break-all'>
                  {zh ? '双向关系反查：' : 'Reverse relation lookup: '}
                  {fileRelations.file.path}
                </CardTitle>
                <CardDescription className='ws-mono text-xs break-all'>
                  {fileRelations.file.file_obj_id} · {formatArchiveBytes(fileRelations.file.logical_bytes)} ·{' '}
                  {fileRelations.file.file_state}
                  {fileRelations.file.deleted_at_ns
                    ? ` · ${zh ? '删除于 ' : 'Deleted '}${formatArchiveTime(fileRelations.file.deleted_at_ns, zh)}`
                    : ''}
                </CardDescription>
              </CardHeader>
              <CardContent className='flex flex-col gap-3 min-w-0'>
                <div className='flex flex-wrap items-end gap-3 text-xs'>
                  <div className='grid gap-1 min-w-0'>
                    <Label htmlFor='rel-dir'>{zh ? '方向' : 'Direction'}</Label>
                    <Select value={relDirection} disabled={busy} onValueChange={setRelDirection}>
                      <SelectTrigger id='rel-dir' className='w-32'>
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        {ARCHIVE_DIRECTIONS.map((d) => (
                          <SelectItem key={d} value={d}>
                            {d}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </div>
                  <div className='grid gap-1 min-w-0'>
                    <Label htmlFor='rel-verb'>{zh ? '动作类型' : 'Verb'}</Label>
                    <Select value={relVerb} disabled={busy} onValueChange={setRelVerb}>
                      <SelectTrigger id='rel-verb' className='w-44'>
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value='all'>{zh ? '全部动作' : 'All verbs'}</SelectItem>
                        {ARCHIVE_VERBS.map((v) => (
                          <SelectItem key={v} value={v}>
                            {v}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </div>
                  <label className='flex items-center gap-2 pb-2 cursor-pointer'>
                    <Checkbox
                      checked={relIncludeStale}
                      disabled={busy}
                      onCheckedChange={(c) => setRelIncludeStale(c === true)}
                    />
                    <span>{zh ? '显示失效引用' : 'Include stale refs'}</span>
                  </label>
                  <Button
                    type='button'
                    size='sm'
                    variant='outline'
                    disabled={busy}
                    onClick={() => queryFileRelations(fileRelations.file.file_obj_id)}
                  >
                    <RefreshCw className='size-3.5' />
                    {zh ? '重新筛选' : 'Apply'}
                  </Button>
                </div>

                {fileRelations.relations.length === 0 ? (
                  <p className='text-sm text-muted-foreground'>
                    {zh ? '当前筛选下没有可见的关联应用。' : 'No visible referencing applications for the selected filters.'}
                  </p>
                ) : (
                  <Table className='w-full table-fixed'>
                    <TableHeader>
                      <TableRow>
                        <TableHead className={cell}>{zh ? '关联应用与动作' : 'Application & verb'}</TableHead>
                        <TableHead className={cell}>{zh ? '时间、来源与次数' : 'Time, source & count'}</TableHead>
                        <TableHead className={cell}>{zh ? '状态与依据' : 'State & evidence'}</TableHead>
                      </TableRow>
                    </TableHeader>
                    <TableBody>
                      {fileRelations.relations.map((rel) => (
                        <TableRow key={rel.rel_fact_id}>
                          <TableCell className={cell}>
                            <Button
                              type='button'
                              variant='link'
                              className='p-0 h-auto underline text-left whitespace-normal break-all'
                              disabled={busy}
                              onClick={() => {
                                setTab('apps')
                                openAppDetail(rel.app_id)
                              }}
                            >
                              {rel.app_name}
                            </Button>
                            <div className='ws-mono text-xs text-muted-foreground'>
                              {rel.verb} ({rel.direction}) · {rel.app_id}
                            </div>
                          </TableCell>
                          <TableCell className={cell}>
                            <div className='ws-num text-xs'>
                              {formatArchiveTime(rel.first_seen_ns, zh)} → {formatArchiveTime(rel.last_seen_ns, zh)}
                            </div>
                            <div className='text-xs text-muted-foreground'>
                              {rel.source} · {rel.action_count}×
                            </div>
                          </TableCell>
                          <TableCell className={cell}>
                            <div className='flex flex-wrap gap-1'>
                              {rel.state === 'stale_deleted' ? (
                                <Badge variant='destructive'>{copy.appArchiveStaleDeleted}</Badge>
                              ) : (
                                <Badge variant='secondary'>{zh ? '活跃引用' : 'Active'}</Badge>
                              )}
                              <StatusBadge status={rel.status} zh={zh} />
                              <ConfidenceBadge confidence={rel.confidence} zh={zh} />
                            </div>
                            <div className='ws-mono text-xs text-muted-foreground mt-1'>{rel.evidence}</div>
                          </TableCell>
                        </TableRow>
                      ))}
                    </TableBody>
                  </Table>
                )}
              </CardContent>
            </Card>
          ) : null}
        </TabsContent>

        <TabsContent value='pins' className='flex flex-col gap-3 min-w-0'>
          <Card className={card.className} data-kind={card.kind}>
            <CardHeader>
              <div className='flex flex-wrap items-center justify-between gap-2'>
                <div>
                  <CardTitle className='text-base flex items-center gap-1.5'>
                    <ShieldCheck className='size-4' />
                    {copy.appArchiveTabPins}
                  </CardTitle>
                  <CardDescription>{copy.pinNoticeNoAuth}</CardDescription>
                </div>
                <Button type='button' size='sm' disabled={busy} onClick={queryPins}>
                  <RefreshCw className='size-3.5' />
                  {pinStore ? copy.refresh : zh ? '读取固定保护' : 'Load pins'}
                </Button>
              </div>
            </CardHeader>
            <CardContent className='flex flex-col gap-3 min-w-0 text-xs'>
              <p className='text-muted-foreground'>{copy.pinNoticeNoRecover}</p>

              <form
                className='flex flex-wrap items-end gap-2'
                onSubmit={(e) => {
                  e.preventDefault()
                  inspectPinRecord()
                }}
              >
                <div className='min-w-0 flex-1 basis-56 grid gap-1.5'>
                  <Label htmlFor='pin-inspect-id'>{zh ? '检查对象或文件是否处于固定保护' : 'Inspect pin status by record ID'}</Label>
                  <Input
                    id='pin-inspect-id'
                    disabled={busy}
                    autoComplete='off'
                    value={inspectId}
                    placeholder='app:... / file:...'
                    onChange={(e) => setInspectId(e.target.value)}
                  />
                </div>
                <Button type='submit' size='sm' variant='outline' disabled={busy || !inspectId.trim()}>
                  <Search className='size-3.5' />
                  {zh ? '查询保护状态' : 'Inspect'}
                </Button>
              </form>

              {inspectResult ? (
                <div className='rounded-md border p-2.5 flex flex-wrap items-center justify-between gap-2'>
                  <div className='min-w-0'>
                    <span className='ws-mono break-all'>{inspectResult.record_id}</span>
                    <div className='flex flex-wrap gap-1.5 mt-1'>
                      <Badge variant={inspectResult.pinned ? 'default' : 'outline'}>
                        {inspectResult.pinned ? (zh ? '受固定保护' : 'Pinned') : zh ? '未固定保护' : 'Not pinned'}
                      </Badge>
                      {inspectResult.active_pin_ids.length > 0 ? (
                        <span className='ws-mono text-muted-foreground break-all'>
                          {inspectResult.active_pin_ids.join(', ')}
                        </span>
                      ) : null}
                      {inspectResult.nearest_expiry_ns ? (
                        <span className='ws-num text-muted-foreground'>
                          {zh ? '最近到期 ' : 'Nearest expiry '}
                          {formatArchiveTime(inspectResult.nearest_expiry_ns, zh)}
                        </span>
                      ) : null}
                    </div>
                  </div>
                  <PinPreviewDialog
                    rootId={inspectResult.record_id}
                    rootLabel={inspectResult.record_id}
                    disabled={busy}
                    onCreated={(created) => setPinStore(created.store)}
                  />
                </div>
              ) : null}

              {pinStore ? (
                <>
                  <Separator />
                  <div className='flex flex-wrap gap-2'>
                    <Badge variant='secondary'>
                      {zh ? `修订 #${pinStore.revision}` : `Revision #${pinStore.revision}`}
                    </Badge>
                    <Badge variant='outline'>
                      {pinStore.persisted ? 'pins.json' : zh ? '尚未落盘（只读空表）' : 'Unpersisted empty view'}
                    </Badge>
                    <Badge variant='default'>
                      {zh ? `生效 ${pinStore.active_count}/${PIN_MAX_PINS}` : `Active ${pinStore.active_count}/${PIN_MAX_PINS}`}
                    </Badge>
                    <Badge variant='outline'>
                      {zh ? `已到期 ${pinStore.expired_count}` : `Expired ${pinStore.expired_count}`}
                    </Badge>
                    <Badge variant='outline'>
                      {zh ? `已解除 ${pinStore.released_count}` : `Released ${pinStore.released_count}`}
                    </Badge>
                  </div>

                  {pinStore.pins.length === 0 ? (
                    <p role='status' className='text-sm text-muted-foreground'>
                      {copy.appArchiveEmptyPins}
                    </p>
                  ) : (
                    <Table className='w-full table-fixed'>
                      <TableHeader>
                        <TableRow>
                          <TableHead className={cell}>{zh ? '保护对象与范围' : 'Target & scope'}</TableHead>
                          <TableHead className={cell}>{zh ? '锁定统计与占用' : 'Locked counts & size'}</TableHead>
                          <TableHead className={cell}>{zh ? '状态与操作' : 'State & action'}</TableHead>
                        </TableRow>
                      </TableHeader>
                      <TableBody>
                        {pinStore.pins.map((pin) => (
                          <TableRow key={pin.pin_id}>
                            <TableCell className={cell}>
                              <div className='font-medium'>{pin.root_label}</div>
                              <div className='ws-mono text-muted-foreground'>
                                {pin.root_kind} · {pin.root_id}
                              </div>
                              <div className='text-muted-foreground mt-1'>
                                {zh ? `深度 ${pin.depth}` : `Depth ${pin.depth}`}
                                {pin.relation_kinds.length > 0 ? ` · ${pin.relation_kinds.join(', ')}` : ''}
                              </div>
                              {pin.note ? <div className='mt-1'>{pin.note}</div> : null}
                            </TableCell>
                            <TableCell className={cell}>
                              <div className='ws-num'>
                                {zh
                                  ? `对象 ${pin.locked_objects} · 关系 ${pin.locked_relations} · 事件 ${pin.locked_events} · 分段 ${pin.locked_segments}`
                                  : `Obj ${pin.locked_objects} · Rel ${pin.locked_relations} · Evt ${pin.locked_events} · Seg ${pin.locked_segments}`}
                              </div>
                              <div className='ws-num text-muted-foreground'>
                                {formatArchiveBytes(pin.estimated_bytes)}
                              </div>
                              <div className='ws-num text-muted-foreground mt-1'>
                                {zh ? '创建于 ' : 'Created '}
                                {formatArchiveTime(pin.created_at_ns, zh)}
                                {pin.expires_at_ns ? ` · ${zh ? '到期 ' : 'Expires '}${formatArchiveTime(pin.expires_at_ns, zh)}` : ''}
                              </div>
                            </TableCell>
                            <TableCell className={cell}>
                              <div className='flex flex-wrap items-center gap-2'>
                                <Badge variant={pin.state === 'active' ? 'default' : 'outline'}>
                                  {pin.state === 'active'
                                    ? zh
                                      ? '保护中'
                                      : 'Active'
                                    : pin.state === 'expired'
                                      ? zh
                                        ? '已到期'
                                        : 'Expired'
                                      : zh
                                        ? '已解除'
                                        : 'Released'}
                                </Badge>
                                {pin.state === 'active' ? (
                                  <Button
                                    type='button'
                                    size='sm'
                                    variant='outline'
                                    disabled={busy}
                                    onClick={() => setReleaseTarget(pin)}
                                  >
                                    <PinOff className='size-3.5' />
                                    {copy.pinReleaseAction}
                                  </Button>
                                ) : null}
                              </div>
                            </TableCell>
                          </TableRow>
                        ))}
                      </TableBody>
                    </Table>
                  )}
                </>
              ) : null}
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>

      <Dialog open={!!releaseTarget} onOpenChange={(next) => { if (!next) setReleaseTarget(null) }}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{copy.pinReleaseConfirmTitle}</DialogTitle>
            <DialogDescription>{copy.pinReleaseConfirmBody}</DialogDescription>
          </DialogHeader>
          {releaseTarget ? (
            <div className='rounded-md border p-3 text-xs min-w-0'>
              <div className='font-medium break-all'>{releaseTarget.root_label}</div>
              <div className='ws-mono text-muted-foreground break-all mt-1'>
                {releaseTarget.pin_id} · {releaseTarget.root_id}
              </div>
            </div>
          ) : null}
          <DialogFooter>
            <Button type='button' size='sm' variant='outline' onClick={() => setReleaseTarget(null)}>
              {copy.storageCancel}
            </Button>
            <Button type='button' size='sm' disabled={busy} onClick={confirmReleasePin}>
              <PinOff className='size-3.5' />
              {copy.pinReleaseAction}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}

function AppDetailBody({
  detail,
  zh,
  busy,
  cell,
  staleLabel,
  onNextSessions,
  onReverseLookup,
}: {
  detail: AppDetailResult
  zh: boolean
  busy: boolean
  cell: string
  staleLabel: string
  onNextSessions: (cursor: string) => void
  onReverseLookup: (fileObjId: string) => void
}) {
  return (
    <div className='flex flex-col gap-3 min-w-0'>
      <div className='flex flex-wrap gap-2 text-xs'>
        <span className='text-muted-foreground'>
          {zh ? '来源' : 'Source'}: <span className='ws-mono'>{detail.profile.source}</span>
        </span>
        <span className='text-muted-foreground break-all'>
          {zh ? '依据' : 'Evidence'}: <span className='ws-mono'>{detail.profile.evidence}</span>
        </span>
        {detail.profile.volume_serial ? (
          <span className='ws-mono text-muted-foreground'>vol:{detail.profile.volume_serial}</span>
        ) : null}
      </div>

      {detail.profile.versions.length > 0 ? (
        <div className='flex flex-wrap items-center gap-1.5'>
          <span className='font-medium'>{zh ? '版本历史' : 'Version history'}:</span>
          {detail.profile.versions.map((ver, i) => (
            <Badge key={`${ver.version}-${i}`} variant='outline' className='ws-mono'>
              {ver.version} ({ver.evidence})
            </Badge>
          ))}
        </div>
      ) : null}

      <div className='flex flex-col gap-2 min-w-0'>
        <h3 className='font-medium text-sm'>
          {zh ? `会话与时间窗分段 (${detail.sessions.length})` : `Sessions & segments (${detail.sessions.length})`}
        </h3>
        {detail.sessions.length === 0 ? (
          <p className='text-muted-foreground'>{zh ? '暂无会话记录。' : 'No sessions recorded.'}</p>
        ) : (
          detail.sessions.map((sess) => (
            <div key={sess.session_id} className='rounded-md border p-2.5 flex flex-col gap-2 min-w-0'>
              <div className='flex flex-wrap items-center justify-between gap-2'>
                <div className='flex flex-wrap items-center gap-1.5 min-w-0'>
                  <span className='font-medium ws-mono'>PID {sess.pid}</span>
                  <span className='ws-mono text-muted-foreground break-all'>{sess.boot_id}</span>
                  <StatusBadge status={sess.status} zh={zh} />
                  <ConfidenceBadge confidence={sess.attribution_confidence} zh={zh} />
                  <Badge variant='outline'>{sess.sealed ? (zh ? '已封口' : 'Sealed') : zh ? '活跃中' : 'Active'}</Badge>
                </div>
                <span className='ws-num text-muted-foreground'>
                  {formatArchiveTime(sess.started_unix_ns, zh)}
                  {sess.ended_unix_ns ? ` → ${formatArchiveTime(sess.ended_unix_ns, zh)}` : ''}
                  {` · ${sess.monotonic_duration_ms} ms`}
                </span>
              </div>

              {sess.segments.length > 0 ? (
                <Table className='w-full table-fixed'>
                  <TableHeader>
                    <TableRow>
                      <TableHead className={cell}>{zh ? '时间窗与分类' : 'Window & category'}</TableHead>
                      <TableHead className={cell}>{zh ? '读写与次数' : 'Counts & I/O'}</TableHead>
                      <TableHead className={cell}>{zh ? '结果与状态' : 'Outcome & status'}</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {sess.segments.map((seg) => (
                      <TableRow key={seg.segment_id}>
                        <TableCell className={cell}>
                          <div className='font-medium'>{seg.action_category}</div>
                          <div className='text-muted-foreground ws-num'>
                            {formatArchiveTime(seg.window_start_ns, zh)} – {formatArchiveTime(seg.window_end_ns, zh)}
                          </div>
                        </TableCell>
                        <TableCell className={cell}>
                          <div className='ws-num'>
                            {seg.count} · R {formatArchiveBytes(seg.read_bytes)} / W {formatArchiveBytes(seg.write_bytes)}
                          </div>
                          {seg.peak_or_delta ? <div className='text-muted-foreground'>{seg.peak_or_delta}</div> : null}
                        </TableCell>
                        <TableCell className={cell}>
                          <div className='flex flex-wrap gap-1'>
                            <Badge variant={seg.outcome === 'error' ? 'destructive' : 'secondary'}>
                              {seg.outcome === 'error' ? (zh ? '异常' : 'Error') : zh ? '正常' : 'Normal'}
                            </Badge>
                            <StatusBadge status={seg.status} zh={zh} />
                            {seg.is_amendment ? <Badge variant='outline'>{zh ? '迟到修正段' : 'Amendment'}</Badge> : null}
                          </div>
                          {seg.gap_reason ? <div className='text-muted-foreground mt-1'>{seg.gap_reason}</div> : null}
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              ) : null}
            </div>
          ))
        )}
        {detail.sessions_next_cursor ? (
          <Button
            type='button'
            size='sm'
            variant='outline'
            disabled={busy}
            onClick={() => detail.sessions_next_cursor && onNextSessions(detail.sessions_next_cursor)}
          >
            {zh ? '下一页会话' : 'Next sessions page'}
          </Button>
        ) : null}
      </div>

      {detail.key_facts.length > 0 ? (
        <div className='flex flex-col gap-1.5 min-w-0'>
          <h3 className='font-medium text-sm'>
            {zh ? `关键事实 (${detail.key_facts.length})` : `Key facts (${detail.key_facts.length})`}
          </h3>
          {detail.key_facts.map((fact) => (
            <div key={fact.fact_id} className='rounded border p-2 flex flex-wrap items-center justify-between gap-2'>
              <div className='min-w-0'>
                <span className='font-medium'>{fact.event_type}</span>: <span className='break-words'>{fact.summary}</span>
                <div className='ws-mono text-muted-foreground break-all'>
                  {formatArchiveTime(fact.unix_ns, zh)} · {fact.source} · {fact.evidence}
                </div>
              </div>
              <div className='flex flex-wrap gap-1 shrink-0'>
                <StatusBadge status={fact.status} zh={zh} />
                <ConfidenceBadge confidence={fact.confidence} zh={zh} />
              </div>
            </div>
          ))}
        </div>
      ) : null}

      {detail.files.length > 0 ? (
        <div className='flex flex-col gap-1.5 min-w-0'>
          <h3 className='font-medium text-sm'>
            {zh ? `关联文件与共享库 (${detail.files.length})` : `Linked files & shared DLLs (${detail.files.length})`}
          </h3>
          <Table className='w-full table-fixed'>
            <TableHeader>
              <TableRow>
                <TableHead className={cell}>{zh ? '路径与动作' : 'Path & verb'}</TableHead>
                <TableHead className={cell}>{zh ? '占用与共享' : 'Size & sharing'}</TableHead>
                <TableHead className={cell}>{zh ? '状态与操作' : 'State & actions'}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {detail.files.map((file) => (
                <TableRow key={`${file.file_obj_id}-${file.verb}`}>
                  <TableCell className={cell}>
                    <div className='font-medium break-all'>{file.path}</div>
                    <div className='ws-mono text-muted-foreground'>
                      {file.verb} ({file.direction}) · {file.action_count}×
                    </div>
                  </TableCell>
                  <TableCell className={cell}>
                    <div className='ws-num'>{formatArchiveBytes(file.logical_bytes)}</div>
                    {file.shared ? (
                      <Badge variant='secondary' className='mt-1'>
                        {zh ? `共享 · ${file.shared_app_count} 应用` : `Shared · ${file.shared_app_count} apps`}
                      </Badge>
                    ) : null}
                  </TableCell>
                  <TableCell className={cell}>
                    <div className='flex flex-wrap items-center gap-1'>
                      {file.file_state === 'deleted' || file.relation_state === 'stale_deleted' ? (
                        <Badge variant='destructive'>{staleLabel}</Badge>
                      ) : (
                        <Badge variant='outline'>{file.file_state}</Badge>
                      )}
                      <Button
                        type='button'
                        size='sm'
                        variant='ghost'
                        disabled={busy}
                        onClick={() => onReverseLookup(file.file_obj_id)}
                      >
                        <Link2 className='size-3.5' />
                        {zh ? '反查' : 'Reverse'}
                      </Button>
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      ) : null}
    </div>
  )
}
