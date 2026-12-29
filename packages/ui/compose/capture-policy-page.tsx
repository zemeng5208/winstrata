import { Link } from '@tanstack/react-router'
import {
  Download,
  Filter,
  History,
  Lock,
  RefreshCw,
  RotateCcw,
  Settings,
  ShieldAlert,
  SlidersHorizontal,
} from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Alert, AlertDescription, AlertTitle } from '../vendor/shadcn-admin/src/components/ui/alert'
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
import { Textarea } from '../vendor/shadcn-admin/src/components/ui/textarea'
import { downloadExport, fetchHostState, formatBytes, normalizeDashboard, normalizeUiStyle, postCommand } from './api'
import {
  buildActivateRequest,
  buildExportPortableRequest,
  buildGetRequest,
  buildImportPortableRequest,
  buildPreviewRequest,
  buildRestoreOfficialRequest,
  buildRollbackRequest,
  buildSaveRequest,
  CAPTURE_MODES,
  draftFromVersion,
  MAX_CUSTOM_ITEMS,
  MAX_CUSTOM_JSON_BYTES,
  MAX_PORTABLE_JSON_BYTES,
  MAX_RULES,
  MAX_SOURCES,
  MAX_VERSIONS,
  parseCustomSampleJson,
  parseExportReply,
  parseImportReply,
  parsePreviewReply,
  parseStoreReply,
  RULE_ACTIONS,
  RULE_FIELDS,
  SAMPLE_CUSTOM_ITEMS,
  utf8ByteLength,
  validatePolicyRule,
  validateSourcePolicy,
  verifyStandard10043,
  type CaptureMode,
  type ExportPortableResult,
  type ImportPortableResult,
  type PolicyDraft,
  type PolicyError,
  type PolicyRule,
  type PolicyStore,
  type PolicyVersion,
  type PreviewResult,
  type PreviewSample,
  type RuleAction,
  type RuleField,
  type SourcePolicy,
} from './capture-policy-query'
import { copyFor, resolveLanguage } from './copy'
import { cardSurface, useHost, usePrivateView, useRefreshState } from './shell'

function modeLabel(mode: CaptureMode, zh: boolean): string {
  switch (mode) {
    case 'detail':
      return zh ? '详细 (detail)' : 'Detail'
    case 'summary':
      return zh ? '摘要 (summary)' : 'Summary'
    case 'aggregate':
      return zh ? '合并聚合 (aggregate)' : 'Aggregate'
    case 'live_only':
      return zh ? '仅实时不落盘 (live_only)' : 'Live only'
  }
}

function actionLabel(action: RuleAction, zh: boolean): string {
  return action === 'include'
    ? zh ? '包含 (include)' : 'Include'
    : zh ? '排除 (exclude)' : 'Exclude'
}

function hitReasonLabel(reason: string, zh: boolean): string {
  switch (reason) {
    case 'self_process_suppressed':
      return zh ? '前置保护：抑制自身进程反馈' : 'Protected: self-process suppressed'
    case 'untagged_raw_packet_dropped':
      return zh ? '前置保护：未标记原始包不落盘' : 'Protected: untagged raw packet dropped'
    case 'outside_collection_scope':
      return zh ? '前置门禁：超出当前采集范围' : 'Scope gate: outside collection scope'
    case 'excluded_by_rule':
      return zh ? '命中排除规则' : 'Matched exclude rule'
    case 'unmatched_include_filter':
      return zh ? '未满足包含条件' : 'Did not satisfy include filter'
    case 'matched_rule':
      return zh ? '命中自定义规则路由' : 'Matched declarative rule'
    case 'critical_event_summary':
      return zh ? '关键事件按摘要保留（不放行全文）' : 'Critical event kept as summary'
    case 'source_default':
      return zh ? '按来源默认策略路由' : 'Source default policy'
    case 'builtin_default':
      return zh ? '内置默认摘要路由' : 'Built-in summary fallback'
    default:
      return reason
  }
}

function clientValidationText(reason: string, zh: boolean): string {
  switch (reason) {
    case 'invalid_version_name':
      return zh
        ? '版本名称须为 1–64 字节，且不能包含首尾空格或控制字符。'
        : 'Version name must be 1–64 bytes without leading/trailing whitespace or control characters.'
    case 'too_many_rules':
      return zh ? `单版本规则最多 ${MAX_RULES} 条。` : `Maximum ${MAX_RULES} rules per version.`
    case 'too_many_sources':
      return zh ? `来源策略最多 ${MAX_SOURCES} 条。` : `Maximum ${MAX_SOURCES} source policies per version.`
    case 'invalid_rule_id':
      return zh
        ? '规则 ID 须为 1–48 字节 ASCII 字母、数字、点、横线或下划线。'
        : 'Rule ID must be 1–48 ASCII letters, digits, dots, hyphens or underscores.'
    case 'duplicate_rule_id':
      return zh ? '存在重复的规则 ID，请保证每条规则 ID 唯一。' : 'Duplicate rule ID found; each rule ID must be unique.'
    case 'invalid_rule_pattern':
      return zh
        ? '匹配值须为 1–240 字节且不含控制字符。'
        : 'Rule pattern must be 1–240 bytes without control characters.'
    case 'invalid_rule_priority':
      return zh ? '优先级须为非负整数。' : 'Priority must be a non-negative integer.'
    case 'invalid_source_id':
      return zh
        ? '来源标识须为 1–48 字节 ASCII 字母、数字、点、横线或下划线。'
        : 'Source ID must be 1–48 ASCII letters, digits, dots, hyphens or underscores.'
    case 'duplicate_source_id':
      return zh ? '来源列表存在重复项。' : 'Duplicate source entry found.'
    case 'rescue_source_forbidden':
      return zh
        ? 'strata.rescue 属于受限救援通道，禁止写入采集与保存策略。'
        : 'strata.rescue is permanently excluded from capture and save policies.'
    case 'invalid_aggregate_window':
      return zh ? '聚合窗口须在 10–3600 秒之间。' : 'Aggregate window must be between 10 and 3600 seconds.'
    case 'invalid_flush_interval':
      return zh ? '刷盘间隔须为 0 或 10–3600 秒。' : 'Flush interval must be 0 or between 10 and 3600 seconds.'
    case 'custom_count_out_of_range':
      return zh
        ? `自定义样本须为 1–${MAX_CUSTOM_ITEMS} 条 JSON 对象数组。`
        : `Custom sample must be a JSON array of 1–${MAX_CUSTOM_ITEMS} items.`
    case 'custom_exceeds_12kib':
      return zh
        ? '自定义样本序列化体积不能超过 12 KiB（12,288 字节）。'
        : 'Custom sample serialized size cannot exceed 12 KiB (12,288 bytes).'
    case 'invalid_json':
      return zh ? '请输入格式正确的 JSON 数组。' : 'Enter a valid JSON array.'
    case 'empty_portable_json':
    case 'invalid_portable_json':
      return zh ? '请粘贴有效的脱敏策略 JSON 对象。' : 'Paste a valid portable policy JSON object.'
    case 'portable_exceeds_12kib':
      return zh
        ? '导入配置不能超过 12 KiB（12,288 字节）。'
        : 'Imported portable JSON cannot exceed 12 KiB (12,288 bytes).'
    case 'missing_expected_revision':
      return zh ? '请先加载最新策略版本，再确认导入。' : 'Load the latest policy revision before confirming import.'
    default:
      return zh ? `输入校验未通过：${reason}` : `Input validation failed: ${reason}`
  }
}

function serverErrorText(err: PolicyError, zh: boolean): string {
  switch (err.code) {
    case 'locked':
      return zh ? '保险库已锁定，请先在设置中解锁后再读取或修改策略。' : 'Vault is locked. Unlock it in Settings first.'
    case 'unavailable':
      return zh
        ? '当前工作区尚未就绪。请先在设置中选择可用的本机存储目录。'
        : 'Workspace is unavailable. Select a local storage directory in Settings first.'
    case 'revision_conflict':
      return zh
        ? `策略版本已更新（当前服务器版本 #${err.current_revision}），本次修改未覆写。请刷新最新策略后重试。`
        : `Policy changed on disk (server revision #${err.current_revision}). Refresh the latest policy before retrying.`
    case 'unsupported_version':
      return zh
        ? '磁盘中的 capture-policy.json 使用了更新的不兼容 schema_version，系统已拒绝覆盖以保护数据。'
        : 'The on-disk capture-policy.json uses a newer unsupported schema_version; writes are blocked to prevent data loss.'
    case 'not_found':
      return zh
        ? '目标策略版本或上一健康版本不存在。'
        : 'Target policy version or last healthy version was not found.'
    case 'permission_denied':
      return zh
        ? '权限不足，无法访问当前工作区策略文件。'
        : 'Permission denied accessing the workspace policy file.'
    case 'invalid_input':
      return zh
        ? '请求参数不符合策略约束（请检查规则上限、字节限额或字段格式）。'
        : 'Request rejected by policy limits (check rule counts, byte caps, or field format).'
  }
}

function formatUnixSecs(secs: number, locale: string, zh: boolean): string {
  if (secs <= 0) return zh ? '内置' : 'Built-in'
  return new Date(secs * 1000).toLocaleString(locale, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hourCycle: 'h23',
  })
}

function policyViewKey(state: ReturnType<typeof useHost>) {
  return JSON.stringify([
    state.user,
    state.selectedRoot,
    state.storage,
    state.onboarding?.scope,
    state.protection?.locked,
    state.protection?.encrypted,
    state.protection?.autoLockSecs,
  ])
}

export function CapturePolicyPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const locked = state.protection?.locked === true
  const ready = state.storage === 'ready' && state.protection?.locked === false
  const identity = policyViewKey(state)

  return (
    <section className='flex flex-col gap-4 min-w-0'>
      <div className='ws-page-head glass ws-card-glass' data-kind={card.kind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <SlidersHorizontal className='size-4 shrink-0' />
            <h1 className='text-lg font-bold tracking-tight'>{copy.capturePolicyTitle}</h1>
            <Badge variant='outline'>policy-v1</Badge>
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>{copy.capturePolicySubtitle}</p>
        </div>
        <div className='flex flex-wrap items-center gap-1.5 shrink-0'>
          <Button size='sm' variant='outline' asChild>
            <Link to='/filters'>
              <Filter />
              {copy.filters}
            </Link>
          </Button>
          <Button size='sm' variant='outline' asChild>
            <Link to='/settings'>
              <Settings />
              {copy.settings}
            </Link>
          </Button>
        </div>
      </div>

      {!ready ? (
        <Card className={card.className} data-kind={card.kind}>
          <CardHeader>
            <CardTitle className='flex items-center gap-2 text-base'>
              <Lock className='size-4' />
              {locked
                ? zh ? '保险库已锁定' : 'Vault Locked'
                : zh ? '请先配置本机工作区' : 'Workspace Setup Required'}
            </CardTitle>
            <CardDescription>
              {locked
                ? zh
                  ? '保险库锁定期间禁止读取、试算或修改采集与保存策略。解锁后即可恢复管理。'
                  : 'Reading, previewing, and editing capture policies are blocked while the vault is locked.'
                : zh
                  ? '当前为空工作区或存储目录未就绪。此页面不会自动创建任何目录或插件配置，请先选择存储位置。'
                  : 'No active workspace directory is ready yet. This page creates zero files or plugin folders until you pick a workspace.'}
            </CardDescription>
          </CardHeader>
          <CardContent className='flex flex-wrap items-center gap-2'>
            <Button size='sm' asChild>
              <Link to='/settings'>{locked ? copy.vaultUnlockAction : copy.settings}</Link>
            </Button>
            {!locked ? (
              <Button size='sm' variant='outline' asChild>
                <Link to='/'>{copy.overview}</Link>
              </Button>
            ) : null}
          </CardContent>
        </Card>
      ) : (
        <CapturePolicyWorkspace key={identity} zh={zh} />
      )}
    </section>
  )
}

function CapturePolicyWorkspace({ zh }: { zh: boolean }) {
  const state = useHost()
  const refreshHost = useRefreshState()
  const locale = zh ? 'zh-CN' : 'en'
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))

  const pending = useRef<AbortController | null>(null)
  const [tab, setTab] = useState<'versions' | 'editor' | 'preview' | 'portable'>('versions')
  const [busy, setBusy] = useState(false)
  const [store, setStore] = useState<PolicyStore | null>(null)
  const [draft, setDraft] = useState<PolicyDraft | null>(null)
  const [draftSourceId, setDraftSourceId] = useState<string>('')
  const [preview, setPreview] = useState<PreviewResult | null>(null)
  const [previewTarget, setPreviewTarget] = useState<'active' | 'draft'>('active')
  const [customJson, setCustomJson] = useState('')
  const [exportVersionId, setExportVersionId] = useState<string>('active')
  const [exportResult, setExportResult] = useState<ExportPortableResult | null>(null)
  const [importJson, setImportJson] = useState('')
  const [importPreview, setImportPreview] = useState<{
    sourceText: string
    result: ImportPortableResult
  } | null>(null)
  const [conflictRevision, setConflictRevision] = useState<number | null>(null)
  const [unsupportedDisk, setUnsupportedDisk] = useState(false)
  const [clearedOnHide, setClearedOnHide] = useState(false)
  const [notice, setNotice] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [restoreDialogOpen, setRestoreDialogOpen] = useState(false)
  const [importDialogOpen, setImportDialogOpen] = useState(false)

  // New rule / source quick-add inputs
  const [newRuleId, setNewRuleId] = useState('custom-rule-1')
  const [newRuleField, setNewRuleField] = useState<RuleField>('path')
  const [newRuleAction, setNewRuleAction] = useState<RuleAction>('exclude')
  const [newRulePattern, setNewRulePattern] = useState('')
  const [newRuleMode, setNewRuleMode] = useState<CaptureMode>('live_only')
  const [newRulePriority, setNewRulePriority] = useState('100')

  const [newSourceId, setNewSourceId] = useState('strata.trace')
  const [newSourceMode, setNewSourceMode] = useState<CaptureMode>('aggregate')
  const [newSourceWindow, setNewSourceWindow] = useState('10')
  const [newSourceFlush, setNewSourceFlush] = useState('300')

  const cancelPending = useCallback(() => {
    pending.current?.abort()
    pending.current = null
  }, [])

  const clearPrivateState = useCallback(() => {
    cancelPending()
    setBusy(false)
    setStore(null)
    setDraft(null)
    setDraftSourceId('')
    setPreview(null)
    setCustomJson('')
    setExportResult(null)
    setImportJson('')
    setImportPreview(null)
    setConflictRevision(null)
    setNotice(null)
    setError(null)
    setRestoreDialogOpen(false)
    setImportDialogOpen(false)
    setNewRuleId('custom-rule-1')
    setNewRulePattern('')
    setNewRulePriority('100')
    setNewSourceId('strata.trace')
    setNewSourceWindow('10')
    setNewSourceFlush('300')
    setClearedOnHide(true)
  }, [cancelPending])

  const [suspended, setSuspended] = useState(false)
  const visibility = useRef(0)
  const viewKey = policyViewKey(state)
  const suspendView = useCallback(() => {
    visibility.current++
    cancelPending()
    setBusy(false)
    setSuspended(true)
    setPreview(null)
    setExportResult(null)
    setImportPreview(null)
    setError(null)
    setNotice(null)
    setRestoreDialogOpen(false)
    setImportDialogOpen(false)
  }, [cancelPending])

  usePrivateView(suspendView, cancelPending)

  // 监测保险库自动锁定，防止结果在外部锁定后停留界面。
  const refreshMs = normalizeDashboard(state.dashboard).refreshMs
  const watchAutoLock =
    (!!store || !!preview || !!draft) &&
    !!state.protection?.encrypted &&
    state.protection.autoLockSecs > 0 &&
    (refreshMs === 0 || refreshMs > 1000)

  useEffect(() => {
    if (!watchAutoLock || suspended) return
    let stopped = false
    let timer: number
    async function pollLock() {
      if (stopped || document.hidden) return
      await refreshHost()
      if (!stopped) timer = window.setTimeout(pollLock, 1000)
    }
    timer = window.setTimeout(pollLock, 1000)
    return () => {
      stopped = true
      window.clearTimeout(timer)
    }
  }, [watchAutoLock, refreshHost, suspended])

  const sendPolicy = useCallback(
    async <T,>(
      body: Record<string, unknown>,
      parse: (raw: unknown) => { ok: true; result: T } | PolicyError | null,
    ): Promise<T | null> => {
      if (document.hidden || pending.current) return null
      const task = new AbortController()
      pending.current = task
      setBusy(true)
      setError(null)
      setNotice(null)
      setClearedOnHide(false)
      try {
        const reply = await postCommand<unknown>(body, task.signal)
        if (task.signal.aborted || document.hidden) return null
        if (!reply.ok) {
          setError(
            reply.error === 'too_large'
              ? zh ? '请求体积超过 16 KiB 宿主上限。' : 'Request exceeded the 16 KiB host limit.'
              : zh ? '策略服务暂不可用，请稍后重试。' : 'Policy host is unavailable. Retry shortly.',
          )
          return null
        }
        const parsed = parse(reply.data)
        if (!parsed) {
          setError(
            zh ? '宿主返回的策略数据结构无效，已拒绝展示。' : 'Invalid policy response received from host.',
          )
          return null
        }
        if (!parsed.ok) {
          if (parsed.code === 'revision_conflict') {
            setConflictRevision(parsed.current_revision)
          } else if (parsed.code === 'unsupported_version') {
            setUnsupportedDisk(true)
          } else if (parsed.code === 'locked' || parsed.code === 'unavailable') {
            clearPrivateState()
            void refreshHost()
          }
          setError(serverErrorText(parsed, zh))
          return null
        }
        setConflictRevision(null)
        setUnsupportedDisk(false)
        return parsed.result
      } finally {
        if (pending.current === task) {
          pending.current = null
          setBusy(false)
        }
      }
    },
    [clearPrivateState, refreshHost, zh],
  )

  const syncStore = useCallback((next: PolicyStore, resetDraft: boolean) => {
    setStore(next)
    if (resetDraft) {
      const active = next.versions.find((v) => v.id === next.active_version_id) ?? next.versions[0]
      if (active) {
        setDraft(draftFromVersion(active))
        setDraftSourceId(active.id)
      }
    }
  }, [])

  const loadStore = useCallback(
    async (resetDraft = true) => {
      const built = buildGetRequest()
      if (!built.ok) return
      const next = await sendPolicy(built.body, parseStoreReply)
      if (next) {
        syncStore(next, resetDraft)
      }
    },
    [sendPolicy, syncStore],
  )

  useEffect(() => {
    if (!suspended && !store && !clearedOnHide) void loadStore(true)
  }, [loadStore, store, suspended, clearedOnHide])

  const resume = useCallback(async () => {
    if (document.hidden || pending.current) return
    const epoch = ++visibility.current
    const valid = () => visibility.current === epoch && !document.hidden
    const current = await fetchHostState().catch(() => null)
    if (!valid() || !current || current.run === 'not_observed') return
    if (current.storage !== 'ready' || current.protection?.locked !== false ||
        policyViewKey(current) !== viewKey) {
      clearPrivateState()
      void refreshHost()
      return
    }
    const request = buildGetRequest()
    if (!request.ok) return
    const next = await sendPolicy(request.body, parseStoreReply)
    if (!valid() || !next) return
    // Retain the previous base revision on a conflict. A save still has to
    // pass the original optimistic check. A hidden preview is never reused.
    if (store && next.revision !== store.revision) {
      setConflictRevision(next.revision)
    } else {
      syncStore(next, !store)
    }
    setSuspended(false)
  }, [clearPrivateState, refreshHost, sendPolicy, store, syncStore, viewKey])

  useEffect(() => {
    if (!suspended) return
    const restore = () => { if (!document.hidden) void resume() }
    document.addEventListener('visibilitychange', restore)
    restore()
    return () => {
      visibility.current++
      document.removeEventListener('visibilitychange', restore)
    }
  }, [resume, suspended])

  const activeVersion: PolicyVersion | null = useMemo(() => {
    if (!store) return null
    return store.versions.find((v) => v.id === store.active_version_id) ?? store.versions[0] ?? null
  }, [store])

  const customBytes = useMemo(() => utf8ByteLength(customJson), [customJson])
  const importBytes = useMemo(() => utf8ByteLength(importJson), [importJson])
  const verifiedImportPreview =
    importPreview && importPreview.sourceText === importJson && !importPreview.result.applied
      ? importPreview.result
      : null

  async function handleSave(activate: boolean) {
    if (!store || !draft) return
    const built = buildSaveRequest(store.revision, draft, activate)
    if (!built.ok) {
      setError(clientValidationText(built.reason, zh))
      return
    }
    const next = await sendPolicy(built.body, parseStoreReply)
    if (next) {
      syncStore(next, activate)
      setNotice(
        activate
          ? zh
            ? `已保存并激活新版本 ${next.active_version_id}（修订 #${next.revision}）。`
            : `Saved and activated ${next.active_version_id} (revision #${next.revision}).`
          : zh
            ? `已保存为新版本（修订 #${next.revision}，当前仍保持 ${next.active_version_id} 生效）。`
            : `Saved as new version (revision #${next.revision}; active stays ${next.active_version_id}).`,
      )
      setTab('versions')
    }
  }

  async function handleActivate(versionId: string) {
    if (!store) return
    const built = buildActivateRequest(store.revision, versionId)
    if (!built.ok) {
      setError(clientValidationText(built.reason, zh))
      return
    }
    const next = await sendPolicy(built.body, parseStoreReply)
    if (next) {
      syncStore(next, true)
      setNotice(
        zh
          ? `已切换生效版本为 ${next.active_version_id}（修订 #${next.revision}）。`
          : `Activated version ${next.active_version_id} (revision #${next.revision}).`,
      )
    }
  }

  async function handleRollback() {
    if (!store) return
    const built = buildRollbackRequest(store.revision)
    if (!built.ok) {
      setError(clientValidationText(built.reason, zh))
      return
    }
    const next = await sendPolicy(built.body, parseStoreReply)
    if (next) {
      syncStore(next, true)
      setNotice(
        zh
          ? `已回退至上一健康版本 ${next.active_version_id}（修订 #${next.revision}）。`
          : `Rolled back to last healthy version ${next.active_version_id} (revision #${next.revision}).`,
      )
    }
  }

  async function handleRestoreOfficial() {
    if (!store) return
    setRestoreDialogOpen(false)
    const built = buildRestoreOfficialRequest(store.revision)
    if (!built.ok) {
      setError(clientValidationText(built.reason, zh))
      return
    }
    const next = await sendPolicy(built.body, parseStoreReply)
    if (next) {
      syncStore(next, true)
      setNotice(
        zh
          ? `已还原官方默认策略（修订 #${next.revision}），个人历史版本已保留。`
          : `Restored Official Default (revision #${next.revision}); personal history versions kept.`,
      )
    }
  }

  async function runPreview(sample: PreviewSample, forceTarget?: 'active' | 'draft') {
    const target = forceTarget ?? previewTarget
    const draftPayload = target === 'draft' ? draft : null
    const built = buildPreviewRequest(draftPayload, sample)
    if (!built.ok) {
      setError(clientValidationText(built.reason, zh))
      return
    }
    const result = await sendPolicy(built.body, parsePreviewReply)
    if (result) {
      setPreview(result)
      setNotice(
        zh
          ? `纯内存试算完成（零落盘）：输入 ${result.accounting.total_input.toLocaleString()} 条，历史预计 ${result.history_persisted_records.toLocaleString()} 条。`
          : `In-memory dry-run complete (0 disk writes): ${result.accounting.total_input.toLocaleString()} input → ${result.history_persisted_records.toLocaleString()} history records.`,
      )
    }
  }

  async function runCustomPreview() {
    const parsed = parseCustomSampleJson(customJson)
    if (!parsed.ok) {
      setError(clientValidationText(parsed.reason, zh))
      return
    }
    await runPreview({ kind: 'custom', items: parsed.items })
  }

  async function handleExport(targetVersionId?: string | null) {
    const versionId =
      targetVersionId !== undefined
        ? targetVersionId
        : exportVersionId === 'active'
          ? null
          : exportVersionId
    const built = buildExportPortableRequest(versionId)
    if (!built.ok) {
      setError(clientValidationText(built.reason, zh))
      return
    }
    const result = await sendPolicy(built.body, parseExportReply)
    if (result) {
      setExportResult(result)
      setTab('portable')
      setNotice(
        zh
          ? `已生成脱敏策略 ${result.version_id}（已剥离用户、工作区与本机路径）。`
          : `Generated redacted portable policy for ${result.version_id}.`,
      )
    }
  }

  async function handleImportPreview() {
    const built = buildImportPortableRequest(importJson, false, null)
    if (!built.ok) {
      setError(clientValidationText(built.reason, zh))
      return
    }
    const result = await sendPolicy(built.body, parseImportReply)
    if (result && !result.applied) {
      setImportPreview({ sourceText: importJson, result })
      setNotice(
        zh
          ? '已完成导入差异预览（尚未写入磁盘）。核对无误后请点击确认导入。'
          : 'Import diff preview ready (nothing written yet). Review and confirm to save.',
      )
    }
  }

  async function handleImportConfirm() {
    if (!store || !verifiedImportPreview) return
    setImportDialogOpen(false)
    const built = buildImportPortableRequest(importJson, true, store.revision)
    if (!built.ok) {
      setError(clientValidationText(built.reason, zh))
      return
    }
    const result = await sendPolicy(built.body, parseImportReply)
    if (result && result.applied && result.store) {
      syncStore(result.store, false)
      setImportPreview(null)
      setImportJson('')
      setTab('versions')
      setNotice(
        zh
          ? `已导入并保存为新版本（修订 #${result.store.revision}，未自动激活，可在版本列表中按需切换）。`
          : `Imported as a new inactive version (revision #${result.store.revision}). Activate it from Versions when ready.`,
      )
    }
  }

  function addDraftRule() {
    if (!draft) return
    if (draft.rules.length >= MAX_RULES) {
      setError(clientValidationText('too_many_rules', zh))
      return
    }
    const priority = Number(newRulePriority.trim())
    const candidate: PolicyRule = {
      id: newRuleId.trim(),
      field: newRuleField,
      action: newRuleAction,
      pattern: newRulePattern.trim(),
      mode: newRuleMode,
      priority: Number.isSafeInteger(priority) && priority >= 0 ? priority : -1,
    }
    const ruleErr = validatePolicyRule(candidate)
    if (ruleErr) {
      setError(clientValidationText(ruleErr, zh))
      return
    }
    if (draft.rules.some((r) => r.id === candidate.id)) {
      setError(clientValidationText('duplicate_rule_id', zh))
      return
    }
    const nextDraft: PolicyDraft = {
      ...draft,
      rules: [...draft.rules, candidate],
    }
    setError(null)
    setDraft(nextDraft)
    setNewRuleId(`custom-rule-${nextDraft.rules.length + 1}`)
    setNewRulePattern('')
  }

  function updateDraftRule(index: number, patch: Partial<PolicyRule>) {
    if (!draft) return
    setDraft({
      ...draft,
      rules: draft.rules.map((rule, idx) => (idx === index ? { ...rule, ...patch } : rule)),
    })
  }

  function removeDraftRule(index: number) {
    if (!draft) return
    setDraft({
      ...draft,
      rules: draft.rules.filter((_, idx) => idx !== index),
    })
  }

  function addDraftSource() {
    if (!draft) return
    if (draft.sources.length >= MAX_SOURCES) {
      setError(clientValidationText('too_many_sources', zh))
      return
    }
    const candidate: SourcePolicy = {
      source: newSourceId.trim(),
      mode: newSourceMode,
      aggregate_window_secs: Number(newSourceWindow.trim()),
      flush_interval_secs: Number(newSourceFlush.trim()),
    }
    const sourceErr = validateSourcePolicy(candidate)
    if (sourceErr) {
      setError(clientValidationText(sourceErr, zh))
      return
    }
    if (draft.sources.some((s) => s.source.toLowerCase() === candidate.source.toLowerCase())) {
      setError(clientValidationText('duplicate_source_id', zh))
      return
    }
    const nextDraft: PolicyDraft = {
      ...draft,
      sources: [...draft.sources, candidate],
    }
    setError(null)
    setDraft(nextDraft)
  }

  function updateDraftSource(index: number, patch: Partial<SourcePolicy>) {
    if (!draft) return
    setDraft({
      ...draft,
      sources: draft.sources.map((src, idx) => (idx === index ? { ...src, ...patch } : src)),
    })
  }

  function removeDraftSource(index: number) {
    if (!draft) return
    setDraft({
      ...draft,
      sources: draft.sources.filter((_, idx) => idx !== index),
    })
  }

  const is10043Verified = preview ? verifyStandard10043(preview) : false

  const modified = useMemo(() => {
    if (!draft) return false
    const original = store?.versions.find(v => v.id === draftSourceId)
    return !original || JSON.stringify(draft) !== JSON.stringify(draftFromVersion(original))
  }, [draft, draftSourceId, store])
  const hold = modified || !!customJson || !!importJson || !!newRulePattern
  if (suspended) {
    return (
      <Alert data-tray-hold={hold || undefined} aria-busy={busy}>
        <ShieldAlert className='size-4' />
        <AlertTitle>{zh ? '策略内容已隐藏' : 'Policy content hidden'}</AlertTitle>
        <AlertDescription>
          {zh ? '核对工作区和解锁状态后可继续编辑，试算和导入预览需要重新运行。' : 'Check the workspace and unlock status to resume editing. Run previews again before importing.'}
          <Button type='button' variant='outline' size='sm' disabled={busy} onClick={() => void resume()}>
            <RefreshCw />{zh ? '重新检查' : 'Check again'}
          </Button>
        </AlertDescription>
      </Alert>
    )
  }

  return (
    <div className='flex flex-col gap-4 min-w-0' data-tray-hold={hold || undefined}>
      {/* Status Summary Bar */}
      <Card className={card.className} data-kind={card.kind}>
        <CardHeader>
          <CardTitle className='text-base'>
            {zh ? '策略状态与版本概览' : 'Policy Status & Revision'}
          </CardTitle>
          <CardDescription>
            {zh
              ? '采集与保存策略按版本保存于用户私有目录 capture-policy.json；strata.rescue 始终排除，不触碰任何插件状态。'
              : 'Versioned policies live in user-private capture-policy.json. strata.rescue stays excluded and plugin state is never altered.'}
          </CardDescription>
          <CardAction>
            <Button
              type='button'
              size='sm'
              variant='outline'
              disabled={busy}
              onClick={() => void loadStore(false)}
            >
              <RefreshCw className='size-3.5' />
              {zh ? '刷新策略' : 'Refresh'}
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent className='flex flex-wrap items-center gap-2 text-xs'>
          <Badge variant='default'>
            {zh ? '当前生效：' : 'Active: '}
            {store ? store.active_version_id : '—'}
          </Badge>
          <Badge variant='secondary' className='ws-mono'>
            {zh ? '修订号 ' : 'Rev '}#{store ? store.revision : '—'}
          </Badge>
          <Badge variant='outline'>
            {!store
              ? zh ? '未加载' : 'Not loaded'
              : store.persisted
                ? zh ? '已落盘保存' : 'Persisted'
                : zh ? '只读官方默认（未写盘）' : 'Built-in default (not yet written)'}
          </Badge>
          <Badge variant='outline'>
            {zh ? '版本数：' : 'Versions: '}
            {store ? `${store.versions.length} / ${MAX_VERSIONS}` : '—'}
          </Badge>
          {store?.last_healthy_version_id ? (
            <Badge variant='secondary'>
              {zh ? '上一健康版本：' : 'Last healthy: '}
              {store.last_healthy_version_id}
            </Badge>
          ) : null}
        </CardContent>
      </Card>

      {clearedOnHide ? (
        <Alert>
          <AlertTitle>{zh ? '隐私视图已清空' : 'Private View Cleared'}</AlertTitle>
          <AlertDescription>
            <div className='flex flex-wrap items-center justify-between gap-2 w-full'>
              <span>
                {zh
                  ? '工作区或访问权限发生变化，已清除原工作区的私密内容。'
                  : 'The workspace or its access changed. The previous private view was cleared.'}
              </span>
              <Button type='button' size='sm' variant='outline' disabled={busy} onClick={() => void loadStore(true)}>
                <RefreshCw className='size-3.5' />
                {zh ? '重新加载策略' : 'Reload Policy'}
              </Button>
            </div>
          </AlertDescription>
        </Alert>
      ) : null}

      {conflictRevision !== null ? (
        <Alert variant='destructive'>
          <ShieldAlert className='size-4' />
          <AlertTitle>{zh ? '检测到策略版本冲突' : 'Policy Revision Conflict'}</AlertTitle>
          <AlertDescription>
            <div className='flex flex-wrap items-center justify-between gap-2 w-full'>
              <span>
                {zh
                  ? `本地修订 #${store?.revision ?? '—'} 已落后于最新修订 #${conflictRevision}，本次写入未覆盖磁盘文件。`
                  : `Local revision #${store?.revision ?? '—'} is behind server revision #${conflictRevision}. Nothing was overwritten.`}
              </span>
              <Button type='button' size='sm' variant='outline' disabled={busy} onClick={() => void loadStore(false)}>
                <RefreshCw className='size-3.5' />
                {zh ? '刷新最新修订' : 'Refresh Latest Revision'}
              </Button>
            </div>
          </AlertDescription>
        </Alert>
      ) : null}

      {unsupportedDisk ? (
        <Alert variant='destructive'>
          <ShieldAlert className='size-4' />
          <AlertTitle>{zh ? '检测到未知高版本策略文件' : 'Unsupported Policy Schema Version'}</AlertTitle>
          <AlertDescription>
            {zh
              ? '磁盘中的 capture-policy.json 版本高于当前客户端支持的 schema_version=1，系统已保护原文件并禁止覆写。'
              : 'capture-policy.json uses a schema_version newer than 1. Writes remain blocked to preserve the file.'}
          </AlertDescription>
        </Alert>
      ) : null}

      {error ? (
        <Alert variant='destructive'>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      ) : null}

      {notice ? (
        <Alert>
          <AlertDescription>{notice}</AlertDescription>
        </Alert>
      ) : null}

      <Tabs
        value={tab}
        onValueChange={(next) => setTab(next as 'versions' | 'editor' | 'preview' | 'portable')}
        className='flex flex-col gap-4'
      >
        <TabsList className='flex flex-wrap h-auto gap-1'>
          <TabsTrigger value='versions'>{zh ? '版本与激活' : 'Versions'}</TabsTrigger>
          <TabsTrigger value='editor'>{zh ? '可视化编辑草稿' : 'Draft Editor'}</TabsTrigger>
          <TabsTrigger value='preview'>{zh ? '试算与 10,043 验算' : 'Dry-Run & 10,043'}</TabsTrigger>
          <TabsTrigger value='portable'>{zh ? '脱敏导出与导入' : 'Portable Export / Import'}</TabsTrigger>
        </TabsList>

        {/* Tab 1: Versions */}
        <TabsContent value='versions' className='flex flex-col gap-4'>
          <Card className={card.className} data-kind={card.kind}>
            <CardHeader>
              <CardTitle className='text-base'>
                {zh ? '官方默认与个人策略版本' : 'Official Default & Personal Versions'}
              </CardTitle>
              <CardDescription>
                {zh
                  ? `最多保留 ${MAX_VERSIONS} 个版本（官方默认、当前生效与上一健康版本永不自动淘汰）。`
                  : `Up to ${MAX_VERSIONS} versions retained; official default, active, and last healthy versions are protected from eviction.`}
              </CardDescription>
              <CardAction>
                <div className='flex flex-wrap items-center gap-1.5'>
                  <Button
                    type='button'
                    size='sm'
                    variant='outline'
                    disabled={busy || !store?.last_healthy_version_id}
                    onClick={() => void handleRollback()}
                  >
                    <History className='size-3.5' />
                    {zh ? '回退上一健康版本' : 'Rollback Last Healthy'}
                  </Button>
                  <Button
                    type='button'
                    size='sm'
                    variant='outline'
                    disabled={busy || !store || store.active_version_id === store.official_default_id}
                    onClick={() => setRestoreDialogOpen(true)}
                  >
                    <RotateCcw className='size-3.5' />
                    {zh ? '还原官方默认' : 'Restore Official Default'}
                  </Button>
                </div>
              </CardAction>
            </CardHeader>
            <CardContent className='overflow-x-auto'>
              {store ? (
                <Table className='block w-full 2xl:table'>
                  <TableHeader className='sr-only 2xl:not-sr-only 2xl:table-header-group'>
                    <TableRow>
                      <TableHead>{zh ? '版本 ID' : 'Version ID'}</TableHead>
                      <TableHead>{zh ? '名称' : 'Name'}</TableHead>
                      <TableHead>{zh ? '状态' : 'Status'}</TableHead>
                      <TableHead>{zh ? '规则 / 来源' : 'Rules / Sources'}</TableHead>
                      <TableHead>{zh ? '创建时间' : 'Created'}</TableHead>
                      <TableHead>{zh ? '操作' : 'Actions'}</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody className='block w-full 2xl:table-row-group'>
                    {store.versions.map((ver) => {
                      const isActive = ver.id === store.active_version_id
                      const isLastHealthy = ver.id === store.last_healthy_version_id
                      return (
                        <TableRow className='grid w-full grid-cols-1 gap-1 py-2 md:grid-cols-2 xl:grid-cols-3 2xl:table-row' key={ver.id}>
                          <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell ws-mono text-xs font-medium'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '版本 ID' : 'Version ID'}</span>{ver.id}</TableCell>
                          <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell font-medium'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '名称' : 'Name'}</span>{ver.name}</TableCell>
                          <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '状态' : 'Status'}</span>
                            <div className='flex flex-wrap items-center gap-1'>
                              {ver.built_in ? (
                                <Badge variant='outline'>{zh ? '官方默认' : 'Official'}</Badge>
                              ) : (
                                <Badge variant='secondary'>{zh ? '个人版本' : 'Personal'}</Badge>
                              )}
                              {isActive ? <Badge variant='default'>{zh ? '当前生效' : 'Active'}</Badge> : null}
                              {isLastHealthy ? (
                                <Badge variant='outline'>{zh ? '上一健康' : 'Last Healthy'}</Badge>
                              ) : null}
                            </div>
                          </TableCell>
                          <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell ws-num text-xs'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '规则 / 来源' : 'Rules / Sources'}</span>
                            {ver.rules.length} / {ver.sources.length}
                          </TableCell>
                          <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell ws-mono text-xs text-muted-foreground'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '创建时间' : 'Created'}</span>
                            {formatUnixSecs(ver.created_unix_s, locale, zh)}
                          </TableCell>
                          <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '操作' : 'Actions'}</span>
                            <div className='flex flex-wrap items-center gap-1.5'>
                              <Button
                                type='button'
                                size='sm'
                                variant='outline'
                                disabled={busy}
                                onClick={() => {
                                  setDraft(draftFromVersion(ver))
                                  setDraftSourceId(ver.id)
                                  setPreviewTarget('draft')
                                  setTab('editor')
                                }}
                              >
                                {zh ? '载入编辑' : 'Edit Copy'}
                              </Button>
                              <Button
                                type='button'
                                size='sm'
                                variant={isActive ? 'secondary' : 'default'}
                                disabled={busy || isActive}
                                onClick={() => void handleActivate(ver.id)}
                              >
                                {isActive ? (zh ? '已生效' : 'Active') : (zh ? '激活' : 'Activate')}
                              </Button>
                              <Button
                                type='button'
                                size='sm'
                                variant='outline'
                                disabled={busy}
                                onClick={() => void handleExport(ver.id)}
                              >
                                <Download className='size-3.5' />
                                {zh ? '脱敏导出' : 'Export'}
                              </Button>
                            </div>
                          </TableCell>
                        </TableRow>
                      )
                    })}
                  </TableBody>
                </Table>
              ) : (
                <p className='text-sm text-muted-foreground'>
                  {busy ? (zh ? '正在加载策略…' : 'Loading policy…') : (zh ? '暂无策略数据，请点击刷新。' : 'No policy loaded. Click Refresh.')}
                </p>
              )}
            </CardContent>
          </Card>
        </TabsContent>

        {/* Tab 2: Visual Draft Editor */}
        <TabsContent value='editor' className='flex flex-col gap-4'>
          {draft ? (
            <>
              <Card className={card.className} data-kind={card.kind}>
                <CardHeader>
                  <CardTitle className='text-base'>
                    {zh ? '编辑策略草稿' : 'Edit Policy Draft'}
                  </CardTitle>
                  <CardDescription>
                    {zh
                      ? `基于版本 ${draftSourceId || '—'} 编辑。前置保护（自身反馈与未标记原始包）及 strata.rescue 排除不可被规则覆盖。`
                      : `Editing from ${draftSourceId || '—'}. Self-write suppression, untagged raw packet drop, and strata.rescue exclusion stay enforced.`}
                  </CardDescription>
                  <CardAction>
                    <Button
                      type='button'
                      size='sm'
                      variant='outline'
                      disabled={busy || !activeVersion}
                      onClick={() => {
                        if (!activeVersion) return
                        setDraft(draftFromVersion(activeVersion))
                        setDraftSourceId(activeVersion.id)
                      }}
                    >
                      <RotateCcw className='size-3.5' />
                      {zh ? '重置为当前生效版本' : 'Reset to Active'}
                    </Button>
                  </CardAction>
                </CardHeader>
                <CardContent className='flex flex-col gap-4'>
                  <div className='grid grid-cols-1 gap-3 md:grid-cols-2 items-end'>
                    <div className='flex flex-col gap-1.5'>
                      <Label htmlFor='policy-draft-name'>
                        {zh ? '新版本名称（1–64 字节）' : 'Version Name (1–64 bytes)'}
                      </Label>
                      <Input
                        id='policy-draft-name'
                        value={draft.name}
                        disabled={busy}
                        onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                        placeholder={zh ? '例如：日常轻量聚合' : 'e.g. Balanced Daily Capture'}
                      />
                    </div>
                    <div className='flex flex-wrap items-center gap-2'>
                      <Button
                        type='button'
                        size='sm'
                        variant='outline'
                        disabled={busy}
                        onClick={() => {
                          setPreviewTarget('draft')
                          setTab('preview')
                          void runPreview({ kind: 'preset', preset: 'standard_10043' }, 'draft')
                        }}
                      >
                        {zh ? '用草稿运行 10,043 试算' : 'Dry-Run Draft (10,043)'}
                      </Button>
                      <Button
                        type='button'
                        size='sm'
                        variant='outline'
                        disabled={busy || !store}
                        onClick={() => void handleSave(false)}
                      >
                        {zh ? '保存为新版本' : 'Save New Version'}
                      </Button>
                      <Button
                        type='button'
                        size='sm'
                        disabled={busy || !store}
                        onClick={() => void handleSave(true)}
                      >
                        {zh ? '保存并激活生效' : 'Save & Activate'}
                      </Button>
                    </div>
                  </div>
                </CardContent>
              </Card>

              {/* Sources Editor */}
              <Card className={card.className} data-kind={card.kind}>
                <CardHeader>
                  <CardTitle className='text-base'>
                    {zh ? `按来源保存模式（${draft.sources.length} / ${MAX_SOURCES}）` : `Per-Source Modes (${draft.sources.length} / ${MAX_SOURCES})`}
                  </CardTitle>
                  <CardDescription>
                    {zh
                      ? '设置每个采集源的默认保存模式、聚合窗口（10–3600 秒）与刷盘间隔（0 或 10–3600 秒）。'
                      : 'Configure default capture mode, aggregate window (10–3600s), and flush interval (0 or 10–3600s) per source.'}
                  </CardDescription>
                </CardHeader>
                <CardContent className='flex flex-col gap-3'>
                  <div className='overflow-x-auto'>
                    <Table className='block w-full 2xl:table'>
                      <TableHeader className='sr-only 2xl:not-sr-only 2xl:table-header-group'>
                        <TableRow>
                          <TableHead>{zh ? '来源 ID' : 'Source'}</TableHead>
                          <TableHead>{zh ? '保存模式' : 'Mode'}</TableHead>
                          <TableHead>{zh ? '聚合窗 (秒)' : 'Window (s)'}</TableHead>
                          <TableHead>{zh ? '刷盘间隔 (秒)' : 'Flush (s)'}</TableHead>
                          <TableHead>{zh ? '操作' : 'Action'}</TableHead>
                        </TableRow>
                      </TableHeader>
                      <TableBody className='block w-full 2xl:table-row-group'>
                        {draft.sources.map((src, index) => (
                          <TableRow className='grid w-full grid-cols-1 gap-1 py-2 md:grid-cols-2 xl:grid-cols-3 2xl:table-row' key={`${src.source}-${index}`}>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell ws-mono text-xs font-medium'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '来源 ID' : 'Source'}</span>{src.source}</TableCell>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '保存模式' : 'Mode'}</span>
                              <Select
                                value={src.mode}
                                disabled={busy}
                                onValueChange={(val) => updateDraftSource(index, { mode: val as CaptureMode })}
                              >
                                <SelectTrigger size='sm'>
                                  <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                  {CAPTURE_MODES.map((m) => (
                                    <SelectItem key={m} value={m}>{modeLabel(m, zh)}</SelectItem>
                                  ))}
                                </SelectContent>
                              </Select>
                            </TableCell>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '聚合窗 (秒)' : 'Window (s)'}</span>
                              <Input
                                className='w-24 ws-mono text-xs'
                                inputMode='numeric'
                                value={String(src.aggregate_window_secs)}
                                disabled={busy}
                                onChange={(e) => {
                                  const num = Number(e.target.value)
                                  if (Number.isInteger(num) && num >= 0) {
                                    updateDraftSource(index, { aggregate_window_secs: num })
                                  }
                                }}
                              />
                            </TableCell>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '刷盘间隔 (秒)' : 'Flush (s)'}</span>
                              <Input
                                className='w-24 ws-mono text-xs'
                                inputMode='numeric'
                                value={String(src.flush_interval_secs)}
                                disabled={busy}
                                onChange={(e) => {
                                  const num = Number(e.target.value)
                                  if (Number.isInteger(num) && num >= 0) {
                                    updateDraftSource(index, { flush_interval_secs: num })
                                  }
                                }}
                              />
                            </TableCell>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '操作' : 'Action'}</span>
                              <Button
                                type='button'
                                size='sm'
                                variant='outline'
                                disabled={busy}
                                onClick={() => removeDraftSource(index)}
                              >
                                {zh ? '移除' : 'Remove'}
                              </Button>
                            </TableCell>
                          </TableRow>
                        ))}
                      </TableBody>
                    </Table>
                  </div>

                  <Separator />

                  <div className='grid grid-cols-1 gap-2 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-5 items-end'>
                    <div className='flex flex-col gap-1'>
                      <Label htmlFor='new-source-id'>{zh ? '来源 ID' : 'Source ID'}</Label>
                      <Input
                        id='new-source-id'
                        className='ws-mono text-xs'
                        value={newSourceId}
                        disabled={busy}
                        onChange={(e) => setNewSourceId(e.target.value)}
                      />
                    </div>
                    <div className='flex flex-col gap-1'>
                      <Label>{zh ? '模式' : 'Mode'}</Label>
                      <Select value={newSourceMode} onValueChange={(v) => setNewSourceMode(v as CaptureMode)}>
                        <SelectTrigger size='sm'><SelectValue /></SelectTrigger>
                        <SelectContent>
                          {CAPTURE_MODES.map((m) => (
                            <SelectItem key={m} value={m}>{modeLabel(m, zh)}</SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </div>
                    <div className='flex flex-col gap-1'>
                      <Label htmlFor='new-source-window'>{zh ? '聚合窗 (s)' : 'Window (s)'}</Label>
                      <Input
                        id='new-source-window'
                        className='ws-mono text-xs'
                        inputMode='numeric'
                        value={newSourceWindow}
                        disabled={busy}
                        onChange={(e) => setNewSourceWindow(e.target.value)}
                      />
                    </div>
                    <div className='flex flex-col gap-1'>
                      <Label htmlFor='new-source-flush'>{zh ? '刷盘 (s)' : 'Flush (s)'}</Label>
                      <Input
                        id='new-source-flush'
                        className='ws-mono text-xs'
                        inputMode='numeric'
                        value={newSourceFlush}
                        disabled={busy}
                        onChange={(e) => setNewSourceFlush(e.target.value)}
                      />
                    </div>
                    <Button type='button' size='sm' variant='outline' disabled={busy} onClick={addDraftSource}>
                      {zh ? '添加来源策略' : 'Add Source'}
                    </Button>
                  </div>
                </CardContent>
              </Card>

              {/* Rules Editor */}
              <Card className={card.className} data-kind={card.kind}>
                <CardHeader>
                  <CardTitle className='text-base'>
                    {zh ? `声明式分流规则（${draft.rules.length} / ${MAX_RULES}）` : `Declarative Rules (${draft.rules.length} / ${MAX_RULES})`}
                  </CardTitle>
                  <CardDescription>
                    {zh
                      ? '匹配顺序：排除优先；同字段包含取或，不同字段包含取且；优先级数值高者优先，同优先级按稳定规则 ID 排序。'
                      : 'Matching order: Exclude first; same-field Include is OR, cross-field Include is AND; higher priority wins, ties break by rule ID.'}
                  </CardDescription>
                </CardHeader>
                <CardContent className='flex flex-col gap-3'>
                  <div className='overflow-x-auto'>
                    <Table className='block w-full 2xl:table'>
                      <TableHeader className='sr-only 2xl:not-sr-only 2xl:table-header-group'>
                        <TableRow>
                          <TableHead>{zh ? '规则 ID' : 'Rule ID'}</TableHead>
                          <TableHead>{zh ? '字段' : 'Field'}</TableHead>
                          <TableHead>{zh ? '动作' : 'Action'}</TableHead>
                          <TableHead>{zh ? '匹配值' : 'Pattern'}</TableHead>
                          <TableHead>{zh ? '路由模式' : 'Mode'}</TableHead>
                          <TableHead>{zh ? '优先级' : 'Priority'}</TableHead>
                          <TableHead>{zh ? '操作' : 'Remove'}</TableHead>
                        </TableRow>
                      </TableHeader>
                      <TableBody className='block w-full 2xl:table-row-group'>
                        {draft.rules.length === 0 ? (
                          <TableRow>
                            <TableCell colSpan={7} className='text-xs text-muted-foreground'>
                              {zh ? '当前无自定义规则，将按来源默认策略与内置安全护栏路由。' : 'No custom rules. Source defaults and built-in guards apply.'}
                            </TableCell>
                          </TableRow>
                        ) : (
                          draft.rules.map((rule, index) => (
                            <TableRow className='grid w-full grid-cols-1 gap-1 py-2 md:grid-cols-2 xl:grid-cols-3 2xl:table-row' key={`${rule.id}-${index}`}>
                              <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell ws-mono text-xs font-medium'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '规则 ID' : 'Rule ID'}</span>{rule.id}</TableCell>
                              <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '字段' : 'Field'}</span>
                                <Select
                                  value={rule.field}
                                  disabled={busy}
                                  onValueChange={(v) => updateDraftRule(index, { field: v as RuleField })}
                                >
                                  <SelectTrigger size='sm'><SelectValue /></SelectTrigger>
                                  <SelectContent>
                                    {RULE_FIELDS.map((f) => (
                                      <SelectItem key={f} value={f}>{f}</SelectItem>
                                    ))}
                                  </SelectContent>
                                </Select>
                              </TableCell>
                              <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '动作' : 'Action'}</span>
                                <Select
                                  value={rule.action}
                                  disabled={busy}
                                  onValueChange={(v) => updateDraftRule(index, { action: v as RuleAction })}
                                >
                                  <SelectTrigger size='sm'><SelectValue /></SelectTrigger>
                                  <SelectContent>
                                    {RULE_ACTIONS.map((a) => (
                                      <SelectItem key={a} value={a}>{actionLabel(a, zh)}</SelectItem>
                                    ))}
                                  </SelectContent>
                                </Select>
                              </TableCell>
                              <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '匹配值' : 'Pattern'}</span>
                                <Input
                                  className='w-full min-w-0 ws-mono text-xs'
                                  value={rule.pattern}
                                  disabled={busy}
                                  onChange={(e) => updateDraftRule(index, { pattern: e.target.value })}
                                />
                              </TableCell>
                              <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '路由模式' : 'Mode'}</span>
                                <Select
                                  value={rule.mode}
                                  disabled={busy}
                                  onValueChange={(v) => updateDraftRule(index, { mode: v as CaptureMode })}
                                >
                                  <SelectTrigger size='sm'><SelectValue /></SelectTrigger>
                                  <SelectContent>
                                    {CAPTURE_MODES.map((m) => (
                                      <SelectItem key={m} value={m}>{modeLabel(m, zh)}</SelectItem>
                                    ))}
                                  </SelectContent>
                                </Select>
                              </TableCell>
                              <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '优先级' : 'Priority'}</span>
                                <Input
                                  className='w-20 ws-mono text-xs'
                                  inputMode='numeric'
                                  value={String(rule.priority)}
                                  disabled={busy}
                                  onChange={(e) => {
                                    const num = Number(e.target.value)
                                    if (Number.isInteger(num) && num >= 0) {
                                      updateDraftRule(index, { priority: num })
                                    }
                                  }}
                                />
                              </TableCell>
                              <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '操作' : 'Remove'}</span>
                                <Button
                                  type='button'
                                  size='sm'
                                  variant='outline'
                                  disabled={busy}
                                  onClick={() => removeDraftRule(index)}
                                >
                                  {zh ? '删除' : 'Delete'}
                                </Button>
                              </TableCell>
                            </TableRow>
                          ))
                        )}
                      </TableBody>
                    </Table>
                  </div>

                  <Separator />

                  <div className='grid grid-cols-1 gap-2 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 items-end'>
                    <div className='flex flex-col gap-1'>
                      <Label htmlFor='new-rule-id'>{zh ? '规则 ID' : 'Rule ID'}</Label>
                      <Input
                        id='new-rule-id'
                        className='ws-mono text-xs'
                        value={newRuleId}
                        disabled={busy}
                        onChange={(e) => setNewRuleId(e.target.value)}
                      />
                    </div>
                    <div className='flex flex-col gap-1'>
                      <Label>{zh ? '字段' : 'Field'}</Label>
                      <Select value={newRuleField} onValueChange={(v) => setNewRuleField(v as RuleField)}>
                        <SelectTrigger size='sm'><SelectValue /></SelectTrigger>
                        <SelectContent>
                          {RULE_FIELDS.map((f) => (
                            <SelectItem key={f} value={f}>{f}</SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </div>
                    <div className='flex flex-col gap-1'>
                      <Label>{zh ? '动作' : 'Action'}</Label>
                      <Select value={newRuleAction} onValueChange={(v) => setNewRuleAction(v as RuleAction)}>
                        <SelectTrigger size='sm'><SelectValue /></SelectTrigger>
                        <SelectContent>
                          {RULE_ACTIONS.map((a) => (
                            <SelectItem key={a} value={a}>{actionLabel(a, zh)}</SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </div>
                    <div className='flex flex-col gap-1'>
                      <Label htmlFor='new-rule-pattern'>{zh ? '匹配值' : 'Pattern'}</Label>
                      <Input
                        id='new-rule-pattern'
                        className='ws-mono text-xs'
                        value={newRulePattern}
                        disabled={busy}
                        onChange={(e) => setNewRulePattern(e.target.value)}
                        placeholder={zh ? '路径/进程/事件名' : 'Path / process / event'}
                      />
                    </div>
                    <div className='flex flex-col gap-1'>
                      <Label>{zh ? '模式' : 'Mode'}</Label>
                      <Select value={newRuleMode} onValueChange={(v) => setNewRuleMode(v as CaptureMode)}>
                        <SelectTrigger size='sm'><SelectValue /></SelectTrigger>
                        <SelectContent>
                          {CAPTURE_MODES.map((m) => (
                            <SelectItem key={m} value={m}>{modeLabel(m, zh)}</SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </div>
                    <div className='flex flex-col gap-1'>
                      <Label htmlFor='new-rule-priority'>{zh ? '优先级' : 'Priority'}</Label>
                      <Input
                        id='new-rule-priority'
                        className='ws-mono text-xs'
                        inputMode='numeric'
                        value={newRulePriority}
                        disabled={busy}
                        onChange={(e) => setNewRulePriority(e.target.value)}
                      />
                    </div>
                    <Button type='button' size='sm' variant='outline' disabled={busy} onClick={addDraftRule}>
                      {zh ? '添加规则' : 'Add Rule'}
                    </Button>
                  </div>
                </CardContent>
              </Card>
            </>
          ) : (
            <Alert>
              <AlertDescription>
                {zh ? '请先在“版本与激活”标签页加载策略版本。' : 'Load a policy version from the Versions tab first.'}
              </AlertDescription>
            </Alert>
          )}
        </TabsContent>

        {/* Tab 3: Dry-Run Preview & 10,043 Verification */}
        <TabsContent value='preview' className='flex flex-col gap-4'>
          <Card className={card.className} data-kind={card.kind}>
            <CardHeader>
              <CardTitle className='text-base'>
                {zh ? '纯内存策略试算与 10,043 精确验算' : 'In-Memory Dry-Run & 10,043 Verification'}
              </CardTitle>
              <CardDescription>
                {zh
                  ? '试算全程在 Core 内存中完成：零写盘、零临时文件、零修改全局压缩统计，live_only 样本绝不落盘。'
                  : 'Runs strictly in Core memory with zero disk writes, zero temp files, and zero global compression counter mutation.'}
              </CardDescription>
            </CardHeader>
            <CardContent className='flex flex-col gap-4'>
              <div className='flex flex-wrap items-center gap-2'>
                <span className='text-xs font-medium text-muted-foreground'>
                  {zh ? '验算目标策略：' : 'Evaluate policy:'}
                </span>
                <Button
                  type='button'
                  size='sm'
                  variant={previewTarget === 'active' ? 'default' : 'outline'}
                  disabled={busy}
                  onClick={() => setPreviewTarget('active')}
                >
                  {zh ? `当前生效策略 (${store?.active_version_id ?? '—'})` : `Active (${store?.active_version_id ?? '—'})`}
                </Button>
                <Button
                  type='button'
                  size='sm'
                  variant={previewTarget === 'draft' ? 'default' : 'outline'}
                  disabled={busy || !draft}
                  onClick={() => setPreviewTarget('draft')}
                >
                  {zh ? `当前编辑草稿 (${draft?.name ?? '—'})` : `Current Draft (${draft?.name ?? '—'})`}
                </Button>
              </div>

              <div className='flex flex-wrap items-center gap-2'>
                <Button
                  type='button'
                  size='sm'
                  disabled={busy || !store}
                  onClick={() => void runPreview({ kind: 'preset', preset: 'standard_10043' })}
                >
                  {zh ? '运行标准 10,043 验算' : 'Run Standard 10,043 Verification'}
                </Button>
                <Button
                  type='button'
                  size='sm'
                  variant='outline'
                  disabled={busy || !store}
                  onClick={() => void runPreview({ kind: 'preset', preset: 'small_mix' })}
                >
                  {zh ? '运行小样本混合试算 (12 条)' : 'Run Small Mixed Sample (12)'}
                </Button>
                {preview ? (
                  <Button type='button' size='sm' variant='outline' disabled={busy} onClick={() => setPreview(null)}>
                    {zh ? '清除试算结果' : 'Clear Result'}
                  </Button>
                ) : null}
              </div>

              <Separator />

              <div className='flex flex-col gap-2'>
                <div className='flex flex-wrap items-center justify-between gap-2'>
                  <Label htmlFor='custom-preview-json'>
                    {zh
                      ? `自定义样本 JSON 数组（1–${MAX_CUSTOM_ITEMS} 条，≤ 12 KiB）`
                      : `Custom Sample JSON Array (1–${MAX_CUSTOM_ITEMS} items, ≤ 12 KiB)`}
                  </Label>
                  <div className='flex items-center gap-2'>
                    <Badge variant={customBytes > MAX_CUSTOM_JSON_BYTES ? 'destructive' : 'outline'} className='ws-mono'>
                      {customBytes} / {MAX_CUSTOM_JSON_BYTES} B
                    </Badge>
                    <Button
                      type='button'
                      size='sm'
                      variant='outline'
                      disabled={busy}
                      onClick={() => setCustomJson(JSON.stringify(SAMPLE_CUSTOM_ITEMS, null, 2))}
                    >
                      {zh ? '填入 3 条示例' : 'Load 3-Item Example'}
                    </Button>
                  </div>
                </div>
                <Textarea
                  id='custom-preview-json'
                  className='ws-mono text-xs min-h-28'
                  value={customJson}
                  disabled={busy}
                  onChange={(e) => setCustomJson(e.target.value)}
                  placeholder='[{"provider":"strata.trace","sequence":1,"event":"file.cache_write","bytes":4096}]'
                />
                <div className='flex flex-wrap items-center gap-2'>
                  <Button
                    type='button'
                    size='sm'
                    variant='outline'
                    disabled={busy || !store || !customJson.trim()}
                    onClick={() => void runCustomPreview()}
                  >
                    {zh ? '运行自定义样本试算' : 'Run Custom Sample Dry-Run'}
                  </Button>
                </div>
              </div>
            </CardContent>
          </Card>

          {preview ? (
            <>
              {/* Preview KPI & Bounds */}
              <div className='grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-4'>
                <Card className={card.className} data-kind={card.kind}>
                  <CardHeader>
                    <CardDescription>{zh ? '实时可见事实' : 'Realtime Visible'}</CardDescription>
                    <CardTitle className='ws-num text-xl'>{preview.realtime_visible.toLocaleString()}</CardTitle>
                  </CardHeader>
                </Card>
                <Card className={card.className} data-kind={card.kind}>
                  <CardHeader>
                    <CardDescription>{zh ? '历史预计保存记录' : 'History Persisted Records'}</CardDescription>
                    <CardTitle className='ws-num text-xl'>{preview.history_persisted_records.toLocaleString()}</CardTitle>
                  </CardHeader>
                </Card>
                <Card className={card.className} data-kind={card.kind}>
                  <CardHeader>
                    <CardDescription>{zh ? '内存缓冲上界' : 'Max Buffer Bound'}</CardDescription>
                    <CardTitle className='ws-num text-xl'>{preview.max_buffer_kib.toLocaleString()} KiB</CardTitle>
                  </CardHeader>
                </Card>
                <Card className={card.className} data-kind={card.kind}>
                  <CardHeader>
                    <CardDescription>{zh ? '最坏刷盘周期（普通 / 性能）' : 'Worst Flush (Ordinary / Metric)'}</CardDescription>
                    <CardTitle className='ws-num text-xl'>
                      {preview.worst_flush_ordinary_sec}s / {preview.worst_flush_metric_sec}s
                    </CardTitle>
                  </CardHeader>
                </Card>
              </div>

              {/* Four Independent Byte Metrics */}
              <Card className={card.className} data-kind={card.kind}>
                <CardHeader>
                  <div className='flex flex-wrap items-center justify-between gap-2'>
                    <CardTitle className='text-base'>
                      {zh ? '四项独立字节核算（分别统计，不合并计算）' : 'Four Independent Byte Metrics (Never Merged)'}
                    </CardTitle>
                    <div className='flex flex-wrap items-center gap-1.5'>
                      <Badge variant='outline' className='ws-mono'>{preview.sample_kind}</Badge>
                      <Badge variant='secondary' className='ws-mono'>{preview.policy_version_id}</Badge>
                      {preview.sample_kind === 'preset:standard_10043' ? (
                        <Badge variant={is10043Verified ? 'default' : 'destructive'}>
                          {is10043Verified
                            ? zh ? '10,043 精确验算通过' : '10,043 Exact Check Passed'
                            : zh ? '当前草稿已改变 10,043 基准分布' : 'Draft Altered 10,043 Baseline'}
                        </Badge>
                      ) : null}
                    </div>
                  </div>
                  <CardDescription>
                    {zh
                      ? '依次独立核算：原始事实字节 → 过滤后字节 → 10 秒窗合并后字节 → Zstd 块压缩后字节（纯内存估算）。'
                      : 'Measured independently at each stage: raw input → after filter → after 10s aggregation → after in-memory Zstd block compression.'}
                  </CardDescription>
                </CardHeader>
                <CardContent className='grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-4'>
                  <div className='rounded-xl border border-border/60 p-3'>
                    <div className='text-xs text-muted-foreground'>{zh ? '1. 原始字节 (raw_bytes)' : '1. Raw (raw_bytes)'}</div>
                    <div className='ws-num text-lg font-semibold mt-1'>{formatBytes(preview.accounting.raw_bytes)}</div>
                    <div className='ws-mono text-xs text-muted-foreground'>{preview.accounting.raw_bytes.toLocaleString()} B</div>
                  </div>
                  <div className='rounded-xl border border-border/60 p-3'>
                    <div className='text-xs text-muted-foreground'>{zh ? '2. 筛后字节 (after_filter_bytes)' : '2. After Filter (after_filter_bytes)'}</div>
                    <div className='ws-num text-lg font-semibold mt-1'>{formatBytes(preview.accounting.after_filter_bytes)}</div>
                    <div className='ws-mono text-xs text-muted-foreground'>{preview.accounting.after_filter_bytes.toLocaleString()} B</div>
                  </div>
                  <div className='rounded-xl border border-border/60 p-3'>
                    <div className='break-all text-xs text-muted-foreground'>{zh ? '3. 合并后字节 (after_aggregate_bytes)' : '3. After Aggregate (after_aggregate_bytes)'}</div>
                    <div className='ws-num text-lg font-semibold mt-1'>{formatBytes(preview.accounting.after_aggregate_bytes)}</div>
                    <div className='ws-mono text-xs text-muted-foreground'>{preview.accounting.after_aggregate_bytes.toLocaleString()} B</div>
                  </div>
                  <div className='rounded-xl border border-border/60 p-3'>
                    <div className='text-xs text-muted-foreground'>{zh ? '4. 压缩后字节 (compressed_bytes)' : '4. Compressed (compressed_bytes)'}</div>
                    <div className='ws-num text-lg font-semibold mt-1'>{formatBytes(preview.accounting.compressed_bytes)}</div>
                    <div className='ws-mono text-xs text-muted-foreground'>{preview.accounting.compressed_bytes.toLocaleString()} B</div>
                  </div>
                </CardContent>
              </Card>

              {/* Accounting Breakdown & Conflicts */}
              <Card className={card.className} data-kind={card.kind}>
                <CardHeader>
                  <CardTitle className='text-base'>
                    {zh ? '流水线精确分流统计' : 'Exact Pipeline Accounting'}
                  </CardTitle>
                </CardHeader>
                <CardContent className='flex flex-col gap-3'>
                  <dl className='grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-5 text-sm'>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '总输入 (total_input)' : 'Total Input'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.total_input.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '聚合输入 (aggregated_input)' : 'Aggregated Input'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.aggregated_input.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '聚合输出桶 (aggregated_buckets)' : 'Aggregated Buckets'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.aggregated_buckets.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '独立变更 (distinct_changes)' : 'Distinct Changes'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.distinct_changes.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '重投去重 (duplicate_delivery)' : 'Duplicate Delivery'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.duplicate_delivery.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '规则排除 (excluded)' : 'Excluded'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.excluded.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '前置保护丢弃 (protected_dropped)' : 'Protected Dropped'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.protected_dropped.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '仅实时 (live_only)' : 'Live Only'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.live_only.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '同键冲突 (key_conflicts)' : 'Key Conflicts'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.key_conflicts.toLocaleString()}</dd>
                    </div>
                    <div>
                      <dt className='text-xs text-muted-foreground'>{zh ? '丢失 (lost)' : 'Lost'}</dt>
                      <dd className='ws-num font-semibold'>{preview.accounting.lost.toLocaleString()}</dd>
                    </div>
                  </dl>

                  {preview.accounting.dedup_bounded ? (
                    <Alert>
                      <AlertDescription>
                        {zh
                          ? `去重表已触发有界容量驱逐（dedup_evicted = ${preview.accounting.dedup_evicted}），用于限制内存占用。`
                          : `Dedup table reached bounded capacity (dedup_evicted = ${preview.accounting.dedup_evicted}).`}
                      </AlertDescription>
                    </Alert>
                  ) : null}

                  {preview.conflict_keys.length > 0 ? (
                    <Alert variant='destructive'>
                      <ShieldAlert className='size-4' />
                      <AlertTitle>{zh ? '发现同键不同内容冲突' : 'Sequence Key Content Conflicts'}</AlertTitle>
                      <AlertDescription className='ws-mono text-xs'>
                        {preview.conflict_keys.join(', ')}
                      </AlertDescription>
                    </Alert>
                  ) : null}
                </CardContent>
              </Card>

              {/* Rule Hits Table */}
              <Card className={card.className} data-kind={card.kind}>
                <CardHeader>
                  <CardTitle className='text-base'>
                    {zh ? '规则命中原因明细' : 'Rule Hits & Routing Reasons'}
                  </CardTitle>
                </CardHeader>
                <CardContent className='overflow-x-auto'>
                  <Table className='block w-full 2xl:table'>
                    <TableHeader className='sr-only 2xl:not-sr-only 2xl:table-header-group'>
                      <TableRow>
                        <TableHead>{zh ? '规则 / 来源 ID' : 'Rule / Source ID'}</TableHead>
                        <TableHead>{zh ? '动作' : 'Action'}</TableHead>
                        <TableHead>{zh ? '模式' : 'Mode'}</TableHead>
                        <TableHead>{zh ? '命中次数' : 'Hits'}</TableHead>
                        <TableHead>{zh ? '命中原因' : 'Reason'}</TableHead>
                      </TableRow>
                    </TableHeader>
                    <TableBody className='block w-full 2xl:table-row-group'>
                      {preview.rule_hits.length === 0 ? (
                        <TableRow>
                          <TableCell colSpan={5} className='text-xs text-muted-foreground'>
                            {zh ? '本次试算无命中记录。' : 'No rule hits recorded.'}
                          </TableCell>
                        </TableRow>
                      ) : (
                        preview.rule_hits.map((hit, idx) => (
                          <TableRow className='grid w-full grid-cols-1 gap-1 py-2 md:grid-cols-2 xl:grid-cols-3 2xl:table-row' key={`${hit.rule_id}-${hit.reason}-${idx}`}>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell ws-mono text-xs font-medium'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '规则 / 来源 ID' : 'Rule / Source ID'}</span>{hit.rule_id}</TableCell>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '动作' : 'Action'}</span>
                              <Badge variant={hit.action === 'exclude' ? 'destructive' : 'secondary'}>
                                {actionLabel(hit.action, zh)}
                              </Badge>
                            </TableCell>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell text-xs'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '模式' : 'Mode'}</span>{modeLabel(hit.mode, zh)}</TableCell>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell ws-num font-semibold'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '命中次数' : 'Hits'}</span>{hit.count.toLocaleString()}</TableCell>
                            <TableCell className='block min-w-0 whitespace-normal break-words 2xl:table-cell text-xs'><span aria-hidden='true' className='mb-1 block text-xs font-normal text-muted-foreground 2xl:hidden'>{zh ? '命中原因' : 'Reason'}</span>
                              <div>{hitReasonLabel(hit.reason, zh)}</div>
                              <div className='ws-mono text-muted-foreground'>{hit.reason}</div>
                            </TableCell>
                          </TableRow>
                        ))
                      )}
                    </TableBody>
                  </Table>
                </CardContent>
              </Card>
            </>
          ) : null}
        </TabsContent>

        {/* Tab 4: Portable Redacted Export & Import with Diff Preview */}
        <TabsContent value='portable' className='flex flex-col gap-4'>
          <div className='grid grid-cols-1 gap-4 xl:grid-cols-2 items-start'>
            <Card className={card.className} data-kind={card.kind}>
              <CardHeader>
                <CardTitle className='text-base'>
                  {zh ? '脱敏导出策略' : 'Redacted Portable Export'}
                </CardTitle>
                <CardDescription>
                  {zh
                    ? '自动剥离用户名、工作区路径、本机绝对路径、密钥、授权与监测数据，仅保留可移植策略规则。'
                    : 'Strips user names, workspace roots, local absolute paths, keys, permissions, and captured data.'}
                </CardDescription>
              </CardHeader>
              <CardContent className='flex flex-col gap-3'>
                <div className='flex flex-wrap items-end gap-2'>
                  <div className='flex flex-col gap-1 min-w-44'>
                    <Label>{zh ? '选择导出版本' : 'Version to Export'}</Label>
                    <Select value={exportVersionId} onValueChange={setExportVersionId}>
                      <SelectTrigger size='sm'><SelectValue /></SelectTrigger>
                      <SelectContent>
                        <SelectItem value='active'>
                          {zh ? `当前生效 (${store?.active_version_id ?? '—'})` : `Active (${store?.active_version_id ?? '—'})`}
                        </SelectItem>
                        {store?.versions.map((ver) => (
                          <SelectItem key={ver.id} value={ver.id}>
                            {ver.id} — {ver.name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </div>
                  <Button type='button' size='sm' disabled={busy || !store} onClick={() => void handleExport()}>
                    {zh ? '生成脱敏 JSON' : 'Generate Redacted JSON'}
                  </Button>
                </div>

                {exportResult ? (
                  <div className='flex flex-col gap-2'>
                    <div className='flex flex-wrap items-center gap-2'>
                      <Badge variant='default'>{zh ? '已脱敏 (redacted=true)' : 'Redacted (true)'}</Badge>
                      <Badge variant='outline' className='ws-mono'>{exportResult.version_id}</Badge>
                      <Badge variant='secondary' className='ws-mono'>
                        {utf8ByteLength(exportResult.portable_json)} B
                      </Badge>
                    </div>
                    <Textarea
                      readOnly
                      className='ws-mono text-xs min-h-40'
                      value={exportResult.portable_json}
                    />
                    <div className='flex flex-wrap gap-2'>
                      <Button
                        type='button'
                        size='sm'
                        variant='outline'
                        onClick={() =>
                          downloadExport(
                            `winstrata-policy-${exportResult.version_id}.json`,
                            exportResult.portable_json,
                            'application/json',
                          )
                        }
                      >
                        <Download className='size-3.5' />
                        {zh ? '下载脱敏 JSON 文件' : 'Download Redacted JSON'}
                      </Button>
                    </div>
                  </div>
                ) : null}
              </CardContent>
            </Card>

            <Card className={card.className} data-kind={card.kind}>
              <CardHeader>
                <CardTitle className='text-base'>
                  {zh ? '导入策略与差异预览' : 'Import Portable Policy with Diff Preview'}
                </CardTitle>
                <CardDescription>
                  {zh
                    ? '限制 ≤ 12 KiB。导入前必须先预览与当前生效策略的差异、范围告警及被拒绝的保护覆盖项，确认后保存为新版本。'
                    : 'Capped at ≤ 12 KiB. Preview rule/source diffs, scope warnings, and rejected guard overrides before saving.'}
                </CardDescription>
              </CardHeader>
              <CardContent className='flex flex-col gap-3'>
                <div className='flex items-center justify-between gap-2'>
                  <Label htmlFor='import-portable-json'>{zh ? '粘贴脱敏策略 JSON' : 'Paste Portable Policy JSON'}</Label>
                  <Badge variant={importBytes > MAX_PORTABLE_JSON_BYTES ? 'destructive' : 'outline'} className='ws-mono'>
                    {importBytes} / {MAX_PORTABLE_JSON_BYTES} B
                  </Badge>
                </div>
                <Textarea
                  id='import-portable-json'
                  className='ws-mono text-xs min-h-40'
                  value={importJson}
                  disabled={busy}
                  onChange={(e) => {
                    setImportJson(e.target.value)
                    if (importPreview) setImportPreview(null)
                  }}
                  placeholder='{"schema_version":1,"name":"Shared Policy","redacted":true,"rules":[],"sources":[]}'
                />
                <div className='flex flex-wrap items-center gap-2'>
                  <Button
                    type='button'
                    size='sm'
                    variant='outline'
                    disabled={busy || !store || !importJson.trim()}
                    onClick={() => void handleImportPreview()}
                  >
                    {zh ? '1. 预览导入差异' : '1. Preview Import Diff'}
                  </Button>
                  <Button
                    type='button'
                    size='sm'
                    disabled={busy || !store || !verifiedImportPreview}
                    onClick={() => setImportDialogOpen(true)}
                  >
                    {zh ? '2. 确认导入为新版本' : '2. Confirm Import'}
                  </Button>
                </div>

                {verifiedImportPreview ? (
                  <div className='rounded-xl border border-border/70 p-3 flex flex-col gap-2 text-xs'>
                    <div className='font-semibold'>
                      {zh ? '差异预览（相对当前生效策略）' : 'Diff Preview (vs Active Policy)'}
                    </div>
                    <dl className='grid grid-cols-2 gap-2 sm:grid-cols-3'>
                      <div>
                        <dt className='text-muted-foreground'>{zh ? '新增规则' : 'Rules Added'}</dt>
                        <dd className='ws-num font-semibold'>{verifiedImportPreview.diff.rules_added}</dd>
                      </div>
                      <div>
                        <dt className='text-muted-foreground'>{zh ? '变更规则' : 'Rules Changed'}</dt>
                        <dd className='ws-num font-semibold'>{verifiedImportPreview.diff.rules_changed}</dd>
                      </div>
                      <div>
                        <dt className='text-muted-foreground'>{zh ? '移除规则' : 'Rules Removed'}</dt>
                        <dd className='ws-num font-semibold'>{verifiedImportPreview.diff.rules_removed}</dd>
                      </div>
                      <div>
                        <dt className='text-muted-foreground'>{zh ? '来源变更' : 'Sources Changed'}</dt>
                        <dd className='ws-num font-semibold'>{verifiedImportPreview.diff.sources_changed}</dd>
                      </div>
                      <div>
                        <dt className='text-muted-foreground'>{zh ? '已拒绝保护覆盖' : 'Protected Overrides Rejected'}</dt>
                        <dd className='ws-num font-semibold'>{verifiedImportPreview.diff.protected_overrides_rejected}</dd>
                      </div>
                    </dl>
                    {verifiedImportPreview.diff.scope_warnings.length > 0 ? (
                      <Alert>
                        <AlertTitle>{zh ? '路径范围提醒' : 'Scope Warnings'}</AlertTitle>
                        <AlertDescription>
                          <ul className='list-disc ps-4 flex flex-col gap-1'>
                            {verifiedImportPreview.diff.scope_warnings.map((warning, idx) => (
                              <li key={idx}>{warning}</li>
                            ))}
                          </ul>
                        </AlertDescription>
                      </Alert>
                    ) : null}
                  </div>
                ) : null}
              </CardContent>
            </Card>
          </div>
        </TabsContent>
      </Tabs>

      {/* Restore Official Default Confirmation Dialog */}
      <Dialog open={restoreDialogOpen} onOpenChange={setRestoreDialogOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{zh ? '确认还原官方默认策略' : 'Restore Official Default Policy'}</DialogTitle>
            <DialogDescription>
              {zh
                ? '此操作会将当前生效策略切换回官方默认版本，并保留您保存的全部个人历史版本，随时可以重新激活。'
                : 'This switches the active policy back to Official Default while preserving all personal versions in history.'}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button type='button' variant='outline' onClick={() => setRestoreDialogOpen(false)}>
              {zh ? '取消' : 'Cancel'}
            </Button>
            <Button type='button' disabled={busy} onClick={() => void handleRestoreOfficial()}>
              {zh ? '确认还原' : 'Restore Default'}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* Import Portable Policy Confirmation Dialog */}
      <Dialog open={importDialogOpen} onOpenChange={setImportDialogOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{zh ? '确认导入脱敏策略' : 'Confirm Portable Policy Import'}</DialogTitle>
            <DialogDescription>
              {verifiedImportPreview
                ? zh
                  ? `本次导入将新增 ${verifiedImportPreview.diff.rules_added} 条规则、修改 ${verifiedImportPreview.diff.rules_changed} 条规则、移除 ${verifiedImportPreview.diff.rules_removed} 条规则、变更 ${verifiedImportPreview.diff.sources_changed} 项来源，并自动拦截 ${verifiedImportPreview.diff.protected_overrides_rejected} 项保护覆盖。导入后保存为新版本（不自动覆盖当前生效版本）。`
                  : `This adds ${verifiedImportPreview.diff.rules_added}, changes ${verifiedImportPreview.diff.rules_changed}, removes ${verifiedImportPreview.diff.rules_removed} rules, updates ${verifiedImportPreview.diff.sources_changed} sources, and rejects ${verifiedImportPreview.diff.protected_overrides_rejected} guard overrides. Saved as a new inactive version.`
                : ''}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button type='button' variant='outline' onClick={() => setImportDialogOpen(false)}>
              {zh ? '取消' : 'Cancel'}
            </Button>
            <Button type='button' disabled={busy || !verifiedImportPreview} onClick={() => void handleImportConfirm()}>
              {zh ? '确认保存为新版本' : 'Save Imported Version'}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}
