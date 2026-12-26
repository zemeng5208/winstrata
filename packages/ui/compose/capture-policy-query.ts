// U05-A：采集与保存策略（policy-v1）8 个动作的严格请求构造与响应校验。
// 严守 #[serde(deny_unknown_fields)]、custom 1..=32 条且 <= 12 KiB、
// revision_conflict 必带 current_revision 及四项独立字节核算。

export const POLICY_SCHEMA_VERSION = 1
export const OFFICIAL_DEFAULT_ID = 'official-default'
export const MAX_VERSIONS = 16
export const MAX_RULES = 64
export const MAX_SOURCES = 32
export const MAX_RULE_ID_BYTES = 48
export const MAX_PATTERN_BYTES = 240
export const MAX_VERSION_NAME_BYTES = 64
export const MAX_CUSTOM_ITEMS = 32
export const MAX_CUSTOM_JSON_BYTES = 12 * 1024
export const MAX_PORTABLE_JSON_BYTES = 12 * 1024
export const MIN_WINDOW_SECS = 10
export const MAX_WINDOW_SECS = 3600
export const MAX_SCOPE_WARNINGS = 32
export const MAX_CONFLICT_KEYS_REPORTED = 8
export const RESCUE_SOURCE = 'strata.rescue'

export const CAPTURE_MODES = ['detail', 'summary', 'aggregate', 'live_only'] as const
export const RULE_ACTIONS = ['include', 'exclude'] as const
export const RULE_FIELDS = ['process', 'app', 'path', 'event', 'protocol', 'ip', 'port', 'iface'] as const
export const PREVIEW_PRESETS = ['standard_10043', 'small_mix'] as const
export const POLICY_ERROR_CODES = [
  'unavailable',
  'locked',
  'revision_conflict',
  'unsupported_version',
  'invalid_input',
  'not_found',
  'permission_denied',
] as const

export type CaptureMode = (typeof CAPTURE_MODES)[number]
export type RuleAction = (typeof RULE_ACTIONS)[number]
export type RuleField = (typeof RULE_FIELDS)[number]
export type PreviewPreset = (typeof PREVIEW_PRESETS)[number]
export type PolicyErrorCode = (typeof POLICY_ERROR_CODES)[number]

export type PolicyRule = {
  id: string
  field: RuleField
  action: RuleAction
  pattern: string
  mode: CaptureMode
  priority: number
}

export type SourcePolicy = {
  source: string
  mode: CaptureMode
  aggregate_window_secs: number
  flush_interval_secs: number
}

export type PolicyDraft = {
  name: string
  rules: PolicyRule[]
  sources: SourcePolicy[]
}

export type PolicyVersion = {
  id: string
  name: string
  built_in: boolean
  created_unix_s: number
  rules: PolicyRule[]
  sources: SourcePolicy[]
}

export type PolicyStore = {
  schema_version: number
  revision: number
  persisted: boolean
  active_version_id: string
  last_healthy_version_id: string | null
  official_default_id: string
  versions: PolicyVersion[]
}

export type PreviewFactInput = {
  device?: string
  provider: string
  epoch?: string
  sequence: number
  timestamp_ns?: number
  event: string
  path?: string
  process?: string
  app?: string
  protocol?: string
  ip?: string
  port?: string
  iface?: string
  result?: string
  bytes?: number
  value?: number
  actor_self?: boolean
  raw_packet?: boolean
  risk_tagged?: boolean
  critical?: boolean
  diff_preview?: string | null
  full_text?: string | null
  sensitive_args?: string | null
  attribution?: string | null
  completeness?: string | null
}

export type PreviewSample =
  | { kind: 'preset'; preset: PreviewPreset }
  | { kind: 'custom'; items: PreviewFactInput[] }

export type RuleHit = {
  rule_id: string
  action: RuleAction
  mode: CaptureMode
  count: number
  reason: string
}

export type PipelineAccounting = {
  total_input: number
  protected_dropped: number
  duplicate_delivery: number
  key_conflicts: number
  excluded: number
  live_only: number
  aggregated_input: number
  aggregated_buckets: number
  distinct_changes: number
  lost: number
  dedup_evicted: number
  dedup_bounded: boolean
  raw_bytes: number
  after_filter_bytes: number
  after_aggregate_bytes: number
  compressed_bytes: number
}

export type PreviewResult = {
  policy_version_id: string
  sample_kind: string
  realtime_visible: number
  history_persisted_records: number
  max_buffer_kib: number
  worst_flush_ordinary_sec: number
  worst_flush_metric_sec: number
  rule_hits: RuleHit[]
  conflict_keys: string[]
  accounting: PipelineAccounting
}

export type ExportPortableResult = {
  schema_version: number
  version_id: string
  redacted: true
  portable_json: string
}

export type PortableDiff = {
  rules_added: number
  rules_changed: number
  rules_removed: number
  sources_changed: number
  scope_warnings: string[]
  protected_overrides_rejected: number
}

export type ImportPortableResult = {
  applied: boolean
  diff: PortableDiff
  store: PolicyStore | null
}

export type PolicyError =
  | { ok: false; code: 'revision_conflict'; current_revision: number }
  | { ok: false; code: Exclude<PolicyErrorCode, 'revision_conflict'> }

export type PolicyReply<T> = { ok: true; result: T } | PolicyError

export type PolicyCommandBody<R extends Record<string, unknown>> = {
  command: 'policy-v1'
  request: R
}

export type BuildResult<R extends Record<string, unknown>> =
  | { ok: true; body: PolicyCommandBody<R> }
  | { ok: false; reason: string }

const encoder = new TextEncoder()

const STORE_KEYS = [
  'schema_version',
  'revision',
  'persisted',
  'active_version_id',
  'last_healthy_version_id',
  'official_default_id',
  'versions',
] as const

const VERSION_KEYS = [
  'id',
  'name',
  'built_in',
  'created_unix_s',
  'rules',
  'sources',
] as const

const RULE_KEYS = ['id', 'field', 'action', 'pattern', 'mode', 'priority'] as const
const SOURCE_KEYS = ['source', 'mode', 'aggregate_window_secs', 'flush_interval_secs'] as const

const PREVIEW_KEYS = [
  'policy_version_id',
  'sample_kind',
  'realtime_visible',
  'history_persisted_records',
  'max_buffer_kib',
  'worst_flush_ordinary_sec',
  'worst_flush_metric_sec',
  'rule_hits',
  'conflict_keys',
  'accounting',
] as const

const RULE_HIT_KEYS = ['rule_id', 'action', 'mode', 'count', 'reason'] as const

const ACCOUNTING_KEYS = [
  'total_input',
  'protected_dropped',
  'duplicate_delivery',
  'key_conflicts',
  'excluded',
  'live_only',
  'aggregated_input',
  'aggregated_buckets',
  'distinct_changes',
  'lost',
  'dedup_evicted',
  'dedup_bounded',
  'raw_bytes',
  'after_filter_bytes',
  'after_aggregate_bytes',
  'compressed_bytes',
] as const

const EXPORT_KEYS = ['schema_version', 'version_id', 'redacted', 'portable_json'] as const

const DIFF_KEYS = [
  'rules_added',
  'rules_changed',
  'rules_removed',
  'sources_changed',
  'scope_warnings',
  'protected_overrides_rejected',
] as const

const IMPORT_KEYS = ['applied', 'diff', 'store'] as const

const FACT_ALLOWED_KEYS = new Set([
  'device',
  'provider',
  'epoch',
  'sequence',
  'timestamp_ns',
  'event',
  'path',
  'process',
  'app',
  'protocol',
  'ip',
  'port',
  'iface',
  'result',
  'bytes',
  'value',
  'actor_self',
  'raw_packet',
  'risk_tagged',
  'critical',
  'diff_preview',
  'full_text',
  'sensitive_args',
  'attribution',
  'completeness',
])

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v)

const exactKeys = (obj: Record<string, unknown>, allowed: readonly string[]) => {
  const keys = Object.keys(obj)
  return keys.length === allowed.length && allowed.every((k) => Object.prototype.hasOwnProperty.call(obj, k))
}

const isSafeUint = (v: unknown): v is number =>
  typeof v === 'number' && Number.isSafeInteger(v) && v >= 0

const isIntIn = (v: unknown, min: number, max: number): v is number =>
  typeof v === 'number' && Number.isSafeInteger(v) && v >= min && v <= max

const hasControl = (text: string) => /\p{Cc}/u.test(text)

export function utf8ByteLength(text: string): number {
  return encoder.encode(text).length
}

const isIdToken = (v: unknown, maxBytes = MAX_RULE_ID_BYTES): v is string =>
  typeof v === 'string' &&
  v.length > 0 &&
  utf8ByteLength(v) <= maxBytes &&
  /^[A-Za-z0-9._-]+$/.test(v)

const isCaptureMode = (v: unknown): v is CaptureMode =>
  typeof v === 'string' && (CAPTURE_MODES as readonly string[]).includes(v)

const isRuleAction = (v: unknown): v is RuleAction =>
  typeof v === 'string' && (RULE_ACTIONS as readonly string[]).includes(v)

const isRuleField = (v: unknown): v is RuleField =>
  typeof v === 'string' && (RULE_FIELDS as readonly string[]).includes(v)

const isPreset = (v: unknown): v is PreviewPreset =>
  typeof v === 'string' && (PREVIEW_PRESETS as readonly string[]).includes(v)

export function validatePolicyRule(raw: unknown): string | null {
  if (!isRecord(raw) || !exactKeys(raw, RULE_KEYS)) return 'invalid_rule_shape'
  if (!isIdToken(raw.id, MAX_RULE_ID_BYTES)) return 'invalid_rule_id'
  if (!isRuleField(raw.field)) return 'invalid_rule_field'
  if (!isRuleAction(raw.action)) return 'invalid_rule_action'
  if (
    typeof raw.pattern !== 'string' ||
    raw.pattern.length === 0 ||
    utf8ByteLength(raw.pattern) > MAX_PATTERN_BYTES ||
    hasControl(raw.pattern)
  ) {
    return 'invalid_rule_pattern'
  }
  if (!isCaptureMode(raw.mode)) return 'invalid_rule_mode'
  if (!isIntIn(raw.priority, 0, 0xffffffff)) return 'invalid_rule_priority'
  return null
}

export function validateSourcePolicy(raw: unknown): string | null {
  if (!isRecord(raw) || !exactKeys(raw, SOURCE_KEYS)) return 'invalid_source_shape'
  if (!isIdToken(raw.source, MAX_RULE_ID_BYTES)) return 'invalid_source_id'
  if (raw.source.toLowerCase() === RESCUE_SOURCE) return 'rescue_source_forbidden'
  if (!isCaptureMode(raw.mode)) return 'invalid_source_mode'
  if (!isIntIn(raw.aggregate_window_secs, MIN_WINDOW_SECS, MAX_WINDOW_SECS)) {
    return 'invalid_aggregate_window'
  }
  if (
    !isSafeUint(raw.flush_interval_secs) ||
    (raw.flush_interval_secs !== 0 &&
      (raw.flush_interval_secs < MIN_WINDOW_SECS || raw.flush_interval_secs > MAX_WINDOW_SECS))
  ) {
    return 'invalid_flush_interval'
  }
  return null
}

export function validatePolicyDraft(draft: unknown): { ok: true; draft: PolicyDraft } | { ok: false; reason: string } {
  if (!isRecord(draft)) return { ok: false, reason: 'invalid_draft' }
  const keys = Object.keys(draft)
  if (!keys.every((k) => k === 'name' || k === 'rules' || k === 'sources')) {
    return { ok: false, reason: 'unknown_draft_field' }
  }
  const { name, rules, sources } = draft
  if (
    typeof name !== 'string' ||
    name.length === 0 ||
    name.trim() !== name ||
    utf8ByteLength(name) > MAX_VERSION_NAME_BYTES ||
    hasControl(name)
  ) {
    return { ok: false, reason: 'invalid_version_name' }
  }
  if (!Array.isArray(rules) || rules.length > MAX_RULES) return { ok: false, reason: 'too_many_rules' }
  if (!Array.isArray(sources) || sources.length > MAX_SOURCES) return { ok: false, reason: 'too_many_sources' }

  const seenRules = new Set<string>()
  const normalizedRules: PolicyRule[] = []
  for (const rule of rules) {
    const err = validatePolicyRule(rule)
    if (err) return { ok: false, reason: err }
    const typed = rule as PolicyRule
    if (seenRules.has(typed.id)) return { ok: false, reason: 'duplicate_rule_id' }
    seenRules.add(typed.id)
    normalizedRules.push({
      id: typed.id,
      field: typed.field,
      action: typed.action,
      pattern: typed.pattern,
      mode: typed.mode,
      priority: typed.priority,
    })
  }

  const seenSources = new Set<string>()
  const normalizedSources: SourcePolicy[] = []
  for (const src of sources) {
    const err = validateSourcePolicy(src)
    if (err) return { ok: false, reason: err }
    const typed = src as SourcePolicy
    const lower = typed.source.toLowerCase()
    if (seenSources.has(lower)) return { ok: false, reason: 'duplicate_source_id' }
    seenSources.add(lower)
    normalizedSources.push({
      source: typed.source,
      mode: typed.mode,
      aggregate_window_secs: typed.aggregate_window_secs,
      flush_interval_secs: typed.flush_interval_secs,
    })
  }

  return {
    ok: true,
    draft: { name, rules: normalizedRules, sources: normalizedSources },
  }
}

function validatePreviewFact(raw: unknown): { ok: true; item: PreviewFactInput } | { ok: false; reason: string } {
  if (!isRecord(raw)) return { ok: false, reason: 'invalid_custom_item' }
  for (const key of Object.keys(raw)) {
    if (!FACT_ALLOWED_KEYS.has(key)) return { ok: false, reason: 'unknown_custom_field' }
  }
  const checkStr = (val: unknown, max: number, required: boolean): boolean => {
    if (val === undefined) return !required
    if (typeof val !== 'string') return false
    if (required && val.length === 0) return false
    return utf8ByteLength(val) <= max && !hasControl(val)
  }
  const checkOptStr = (val: unknown, max: number): boolean => {
    if (val === undefined || val === null) return true
    return typeof val === 'string' && utf8ByteLength(val) <= max && !hasControl(val)
  }

  if (!checkStr(raw.provider, 240, true)) return { ok: false, reason: 'invalid_custom_provider' }
  if (!checkStr(raw.event, 240, true)) return { ok: false, reason: 'invalid_custom_event' }
  if (!isSafeUint(raw.sequence)) return { ok: false, reason: 'invalid_custom_sequence' }
  if (raw.device !== undefined && !checkStr(raw.device, 240, true)) return { ok: false, reason: 'invalid_custom_device' }
  if (raw.epoch !== undefined && !checkStr(raw.epoch, 240, true)) return { ok: false, reason: 'invalid_custom_epoch' }
  if (raw.timestamp_ns !== undefined && (typeof raw.timestamp_ns !== 'number' || !Number.isSafeInteger(raw.timestamp_ns))) {
    return { ok: false, reason: 'invalid_custom_timestamp' }
  }
  if (!checkStr(raw.path, 260, false)) return { ok: false, reason: 'invalid_custom_path' }
  for (const field of ['process', 'app', 'protocol', 'ip', 'port', 'iface', 'result'] as const) {
    if (!checkStr(raw[field], 240, false)) return { ok: false, reason: 'invalid_custom_field' }
  }
  if (raw.bytes !== undefined && !isSafeUint(raw.bytes)) return { ok: false, reason: 'invalid_custom_bytes' }
  if (raw.value !== undefined && (typeof raw.value !== 'number' || !Number.isSafeInteger(raw.value))) {
    return { ok: false, reason: 'invalid_custom_value' }
  }
  for (const flag of ['actor_self', 'raw_packet', 'risk_tagged', 'critical'] as const) {
    if (raw[flag] !== undefined && typeof raw[flag] !== 'boolean') {
      return { ok: false, reason: 'invalid_custom_flag' }
    }
  }
  for (const longOpt of ['diff_preview', 'full_text', 'sensitive_args'] as const) {
    if (!checkOptStr(raw[longOpt], 1024)) return { ok: false, reason: 'invalid_custom_text' }
  }
  for (const shortOpt of ['attribution', 'completeness'] as const) {
    if (!checkOptStr(raw[shortOpt], 240)) return { ok: false, reason: 'invalid_custom_meta' }
  }
  return { ok: true, item: raw as PreviewFactInput }
}

export function validatePreviewSample(
  sample: unknown,
): { ok: true; sample: PreviewSample; bytes: number } | { ok: false; reason: string } {
  if (!isRecord(sample)) return { ok: false, reason: 'invalid_sample' }
  if (sample.kind === 'preset') {
    if (!exactKeys(sample, ['kind', 'preset']) || !isPreset(sample.preset)) {
      return { ok: false, reason: 'invalid_preset' }
    }
    return { ok: true, sample: { kind: 'preset', preset: sample.preset }, bytes: 0 }
  }
  if (sample.kind === 'custom') {
    if (!exactKeys(sample, ['kind', 'items']) || !Array.isArray(sample.items)) {
      return { ok: false, reason: 'invalid_custom_items' }
    }
    if (sample.items.length < 1 || sample.items.length > MAX_CUSTOM_ITEMS) {
      return { ok: false, reason: 'custom_count_out_of_range' }
    }
    const items: PreviewFactInput[] = []
    for (const raw of sample.items) {
      const checked = validatePreviewFact(raw)
      if (!checked.ok) return checked
      items.push(checked.item)
    }
    const bytes = utf8ByteLength(JSON.stringify(items))
    if (bytes > MAX_CUSTOM_JSON_BYTES) {
      return { ok: false, reason: 'custom_exceeds_12kib' }
    }
    return { ok: true, sample: { kind: 'custom', items }, bytes }
  }
  return { ok: false, reason: 'invalid_sample_kind' }
}

export function parseCustomSampleJson(
  text: string,
): { ok: true; items: PreviewFactInput[]; bytes: number } | { ok: false; reason: string } {
  const trimmed = text.trim()
  if (!trimmed) return { ok: false, reason: 'custom_count_out_of_range' }
  let parsed: unknown
  try {
    parsed = JSON.parse(trimmed)
  } catch {
    return { ok: false, reason: 'invalid_json' }
  }
  const checked = validatePreviewSample({ kind: 'custom', items: parsed })
  if (!checked.ok) return checked
  if (checked.sample.kind !== 'custom') return { ok: false, reason: 'invalid_sample_kind' }
  return { ok: true, items: checked.sample.items, bytes: checked.bytes }
}

// 1. action: get
export function buildGetRequest(): BuildResult<{ action: 'get' }> {
  return { ok: true, body: { command: 'policy-v1', request: { action: 'get' } } }
}

// 2. action: preview
export function buildPreviewRequest(
  draft: PolicyDraft | null,
  sample: PreviewSample,
): BuildResult<{ action: 'preview'; draft: PolicyDraft | null; sample: PreviewSample }> {
  let cleanDraft: PolicyDraft | null = null
  if (draft !== null) {
    const checkedDraft = validatePolicyDraft(draft)
    if (!checkedDraft.ok) return checkedDraft
    cleanDraft = checkedDraft.draft
  }
  const checkedSample = validatePreviewSample(sample)
  if (!checkedSample.ok) return checkedSample
  return {
    ok: true,
    body: {
      command: 'policy-v1',
      request: {
        action: 'preview',
        draft: cleanDraft,
        sample: checkedSample.sample,
      },
    },
  }
}

// 3. action: save
export function buildSaveRequest(
  expectedRevision: number,
  draft: PolicyDraft,
  activate: boolean,
): BuildResult<{ action: 'save'; expected_revision: number; draft: PolicyDraft; activate: boolean }> {
  if (!isSafeUint(expectedRevision)) return { ok: false, reason: 'invalid_revision' }
  if (typeof activate !== 'boolean') return { ok: false, reason: 'invalid_activate' }
  const checkedDraft = validatePolicyDraft(draft)
  if (!checkedDraft.ok) return checkedDraft
  return {
    ok: true,
    body: {
      command: 'policy-v1',
      request: {
        action: 'save',
        expected_revision: expectedRevision,
        draft: checkedDraft.draft,
        activate,
      },
    },
  }
}

// 4. action: activate
export function buildActivateRequest(
  expectedRevision: number,
  versionId: string,
): BuildResult<{ action: 'activate'; expected_revision: number; version_id: string }> {
  if (!isSafeUint(expectedRevision)) return { ok: false, reason: 'invalid_revision' }
  if (!isIdToken(versionId, MAX_RULE_ID_BYTES)) return { ok: false, reason: 'invalid_version_id' }
  return {
    ok: true,
    body: {
      command: 'policy-v1',
      request: {
        action: 'activate',
        expected_revision: expectedRevision,
        version_id: versionId,
      },
    },
  }
}

// 5. action: restore_official
export function buildRestoreOfficialRequest(
  expectedRevision: number,
): BuildResult<{ action: 'restore_official'; expected_revision: number }> {
  if (!isSafeUint(expectedRevision)) return { ok: false, reason: 'invalid_revision' }
  return {
    ok: true,
    body: {
      command: 'policy-v1',
      request: {
        action: 'restore_official',
        expected_revision: expectedRevision,
      },
    },
  }
}

// 6. action: rollback
export function buildRollbackRequest(
  expectedRevision: number,
): BuildResult<{ action: 'rollback'; expected_revision: number }> {
  if (!isSafeUint(expectedRevision)) return { ok: false, reason: 'invalid_revision' }
  return {
    ok: true,
    body: {
      command: 'policy-v1',
      request: {
        action: 'rollback',
        expected_revision: expectedRevision,
      },
    },
  }
}

// 7. action: export_portable
export function buildExportPortableRequest(
  versionId: string | null,
): BuildResult<{ action: 'export_portable'; version_id: string | null }> {
  if (versionId !== null && !isIdToken(versionId, MAX_RULE_ID_BYTES)) {
    return { ok: false, reason: 'invalid_version_id' }
  }
  return {
    ok: true,
    body: {
      command: 'policy-v1',
      request: {
        action: 'export_portable',
        version_id: versionId,
      },
    },
  }
}

// 8. action: import_portable
export function buildImportPortableRequest(
  portableJson: string,
  apply: boolean,
  expectedRevision: number | null,
): BuildResult<{
  action: 'import_portable'
  portable_json: string
  apply: boolean
  expected_revision: number | null
}> {
  if (typeof portableJson !== 'string' || portableJson.trim().length === 0) {
    return { ok: false, reason: 'empty_portable_json' }
  }
  if (utf8ByteLength(portableJson) > MAX_PORTABLE_JSON_BYTES) {
    return { ok: false, reason: 'portable_exceeds_12kib' }
  }
  try {
    const parsed: unknown = JSON.parse(portableJson)
    if (!isRecord(parsed)) return { ok: false, reason: 'invalid_portable_json' }
  } catch {
    return { ok: false, reason: 'invalid_portable_json' }
  }
  if (typeof apply !== 'boolean') return { ok: false, reason: 'invalid_apply' }
  if (apply) {
    if (!isSafeUint(expectedRevision)) return { ok: false, reason: 'missing_expected_revision' }
  } else if (expectedRevision !== null && !isSafeUint(expectedRevision)) {
    return { ok: false, reason: 'invalid_revision' }
  }
  return {
    ok: true,
    body: {
      command: 'policy-v1',
      request: {
        action: 'import_portable',
        portable_json: portableJson,
        apply,
        expected_revision: apply ? expectedRevision : null,
      },
    },
  }
}

export function parsePolicyError(raw: unknown): PolicyError | null {
  if (!isRecord(raw) || raw.ok !== false || typeof raw.code !== 'string') return null
  if (!(POLICY_ERROR_CODES as readonly string[]).includes(raw.code)) return null
  if (raw.code === 'revision_conflict') {
    if (!exactKeys(raw, ['ok', 'code', 'current_revision']) || !isSafeUint(raw.current_revision)) {
      return null
    }
    return { ok: false, code: 'revision_conflict', current_revision: raw.current_revision }
  }
  if (!exactKeys(raw, ['ok', 'code'])) return null
  return { ok: false, code: raw.code as Exclude<PolicyErrorCode, 'revision_conflict'> }
}

function parsePolicyVersion(raw: unknown): PolicyVersion | null {
  if (!isRecord(raw) || !exactKeys(raw, VERSION_KEYS)) return null
  if (
    !isIdToken(raw.id, MAX_RULE_ID_BYTES) ||
    typeof raw.name !== 'string' ||
    raw.name.length === 0 ||
    utf8ByteLength(raw.name) > MAX_VERSION_NAME_BYTES ||
    typeof raw.built_in !== 'boolean' ||
    !isSafeUint(raw.created_unix_s) ||
    !Array.isArray(raw.rules) ||
    raw.rules.length > MAX_RULES ||
    !Array.isArray(raw.sources) ||
    raw.sources.length > MAX_SOURCES
  ) {
    return null
  }
  for (const rule of raw.rules) {
    if (validatePolicyRule(rule) !== null) return null
  }
  for (const src of raw.sources) {
    if (validateSourcePolicy(src) !== null) return null
  }
  return raw as PolicyVersion
}

export function parsePolicyStore(raw: unknown): PolicyStore | null {
  if (!isRecord(raw) || !exactKeys(raw, STORE_KEYS)) return null
  if (
    raw.schema_version !== POLICY_SCHEMA_VERSION ||
    !isSafeUint(raw.revision) ||
    typeof raw.persisted !== 'boolean' ||
    !isIdToken(raw.active_version_id, MAX_RULE_ID_BYTES) ||
    (raw.last_healthy_version_id !== null && !isIdToken(raw.last_healthy_version_id, MAX_RULE_ID_BYTES)) ||
    raw.official_default_id !== OFFICIAL_DEFAULT_ID ||
    !Array.isArray(raw.versions) ||
    raw.versions.length < 1 ||
    raw.versions.length > MAX_VERSIONS
  ) {
    return null
  }
  const seen = new Set<string>()
  for (const entry of raw.versions) {
    const version = parsePolicyVersion(entry)
    if (!version || seen.has(version.id)) return null
    seen.add(version.id)
  }
  if (!seen.has(OFFICIAL_DEFAULT_ID) || !seen.has(raw.active_version_id)) return null
  if (raw.last_healthy_version_id !== null && !seen.has(raw.last_healthy_version_id)) return null
  return raw as PolicyStore
}

export function parsePreviewResult(raw: unknown): PreviewResult | null {
  if (!isRecord(raw) || !exactKeys(raw, PREVIEW_KEYS)) return null
  if (
    !isIdToken(raw.policy_version_id, MAX_RULE_ID_BYTES) ||
    typeof raw.sample_kind !== 'string' ||
    raw.sample_kind.length === 0 ||
    !isSafeUint(raw.realtime_visible) ||
    !isSafeUint(raw.history_persisted_records) ||
    !isSafeUint(raw.max_buffer_kib) ||
    !isSafeUint(raw.worst_flush_ordinary_sec) ||
    !isSafeUint(raw.worst_flush_metric_sec) ||
    !Array.isArray(raw.rule_hits) ||
    !Array.isArray(raw.conflict_keys) ||
    raw.conflict_keys.length > MAX_CONFLICT_KEYS_REPORTED
  ) {
    return null
  }
  for (const key of raw.conflict_keys) {
    if (typeof key !== 'string' || key.length === 0) return null
  }
  for (const hit of raw.rule_hits) {
    if (
      !isRecord(hit) ||
      !exactKeys(hit, RULE_HIT_KEYS) ||
      typeof hit.rule_id !== 'string' ||
      hit.rule_id.length === 0 ||
      !isRuleAction(hit.action) ||
      !isCaptureMode(hit.mode) ||
      !isSafeUint(hit.count) ||
      typeof hit.reason !== 'string' ||
      hit.reason.length === 0
    ) {
      return null
    }
  }
  const acc = raw.accounting
  if (!isRecord(acc) || !exactKeys(acc, ACCOUNTING_KEYS)) return null
  if (typeof acc.dedup_bounded !== 'boolean') return null
  const numericFields = [
    'total_input',
    'protected_dropped',
    'duplicate_delivery',
    'key_conflicts',
    'excluded',
    'live_only',
    'aggregated_input',
    'aggregated_buckets',
    'distinct_changes',
    'lost',
    'dedup_evicted',
    'raw_bytes',
    'after_filter_bytes',
    'after_aggregate_bytes',
    'compressed_bytes',
  ] as const
  for (const field of numericFields) {
    if (!isSafeUint(acc[field])) return null
  }
  const typedAcc = acc as PipelineAccounting
  const sum =
    typedAcc.protected_dropped +
    typedAcc.duplicate_delivery +
    typedAcc.key_conflicts +
    typedAcc.excluded +
    typedAcc.live_only +
    typedAcc.aggregated_input +
    typedAcc.distinct_changes +
    typedAcc.lost
  if (sum !== typedAcc.total_input) return null
  if (raw.realtime_visible !== typedAcc.live_only + typedAcc.aggregated_input + typedAcc.distinct_changes) {
    return null
  }
  if (raw.history_persisted_records !== typedAcc.distinct_changes + typedAcc.aggregated_buckets) {
    return null
  }
  return raw as PreviewResult
}

export function verifyStandard10043(result: PreviewResult): boolean {
  const a = result.accounting
  return (
    result.sample_kind === 'preset:standard_10043' &&
    a.total_input === 10_043 &&
    a.aggregated_input === 10_000 &&
    a.duplicate_delivery === 2 &&
    a.excluded === 40 &&
    a.distinct_changes === 1 &&
    a.protected_dropped === 0 &&
    a.live_only === 0 &&
    a.key_conflicts === 0 &&
    a.lost === 0 &&
    a.raw_bytes > 0 &&
    a.after_filter_bytes > 0 &&
    a.after_aggregate_bytes > 0 &&
    a.compressed_bytes > 0
  )
}

export function parseExportPortableResult(raw: unknown): ExportPortableResult | null {
  if (!isRecord(raw) || !exactKeys(raw, EXPORT_KEYS)) return null
  if (
    raw.schema_version !== POLICY_SCHEMA_VERSION ||
    !isIdToken(raw.version_id, MAX_RULE_ID_BYTES) ||
    raw.redacted !== true ||
    typeof raw.portable_json !== 'string' ||
    raw.portable_json.length === 0 ||
    utf8ByteLength(raw.portable_json) > MAX_PORTABLE_JSON_BYTES
  ) {
    return null
  }
  return raw as ExportPortableResult
}

export function parseImportPortableResult(raw: unknown): ImportPortableResult | null {
  if (!isRecord(raw) || !exactKeys(raw, IMPORT_KEYS)) return null
  if (typeof raw.applied !== 'boolean') return null
  const diff = raw.diff
  if (!isRecord(diff) || !exactKeys(diff, DIFF_KEYS)) return null
  if (
    !isSafeUint(diff.rules_added) ||
    !isSafeUint(diff.rules_changed) ||
    !isSafeUint(diff.rules_removed) ||
    !isSafeUint(diff.sources_changed) ||
    !isSafeUint(diff.protected_overrides_rejected) ||
    !Array.isArray(diff.scope_warnings) ||
    diff.scope_warnings.length > MAX_SCOPE_WARNINGS
  ) {
    return null
  }
  for (const warning of diff.scope_warnings) {
    if (typeof warning !== 'string' || warning.length === 0) return null
  }
  if (raw.applied) {
    const store = parsePolicyStore(raw.store)
    if (!store) return null
    return { applied: true, diff: diff as PortableDiff, store }
  }
  if (raw.store !== null) return null
  return { applied: false, diff: diff as PortableDiff, store: null }
}

function parseEnvelope<T>(raw: unknown, parseResult: (v: unknown) => T | null): PolicyReply<T> | null {
  if (!isRecord(raw)) return null
  if (raw.ok === false) return parsePolicyError(raw)
  if (raw.ok === true && exactKeys(raw, ['ok', 'result'])) {
    const result = parseResult(raw.result)
    return result ? { ok: true, result } : null
  }
  return null
}

export function parseStoreReply(raw: unknown): PolicyReply<PolicyStore> | null {
  return parseEnvelope(raw, parsePolicyStore)
}

export function parsePreviewReply(raw: unknown): PolicyReply<PreviewResult> | null {
  return parseEnvelope(raw, parsePreviewResult)
}

export function parseExportReply(raw: unknown): PolicyReply<ExportPortableResult> | null {
  return parseEnvelope(raw, parseExportPortableResult)
}

export function parseImportReply(raw: unknown): PolicyReply<ImportPortableResult> | null {
  return parseEnvelope(raw, parseImportPortableResult)
}

export function draftFromVersion(version: PolicyVersion): PolicyDraft {
  return {
    name: version.built_in ? `${version.name} Copy` : version.name,
    rules: version.rules.map((r) => ({ ...r })),
    sources: version.sources.map((s) => ({ ...s })),
  }
}

export const SAMPLE_CUSTOM_ITEMS: PreviewFactInput[] = [
  {
    provider: 'strata.trace',
    sequence: 1,
    event: 'file.cache_write',
    app: 'browser',
    process: 'browser.exe',
    bytes: 4096,
    value: 4096,
  },
  {
    provider: 'strata.trace',
    sequence: 1,
    event: 'file.cache_write',
    app: 'browser',
    process: 'browser.exe',
    bytes: 4096,
    value: 4096,
  },
  {
    provider: 'strata.startup',
    sequence: 2,
    event: 'startup.changed',
    app: 'helper',
    process: 'installer.exe',
    bytes: 256,
    value: 1,
    critical: true,
    diff_preview: 'added Run\\Helper',
  },
]
