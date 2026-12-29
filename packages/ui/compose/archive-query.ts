// archive-v1 请求校验与响应严格解析。纳秒时间戳按规范有符号 i64 十进制串、commit/sequence 按无符号 u64 十进制串处理，不经过 JS 浮点数。

const I64_MIN = -9223372036854775808n
const I64_MAX = 9223372036854775807n
const U64_MAX = 18446744073709551615n
const UTF8 = new TextEncoder()

export const ARCHIVE_MAX_LIMIT = 50
export const ARCHIVE_MAX_TEXT_BYTES = 128
export const ARCHIVE_MAX_ID_BYTES = 256
export const ARCHIVE_MAX_CURSOR_BYTES = 256
export const PIN_MAX_DEPTH = 3
export const PIN_MAX_RELATION_KINDS = 8
export const PIN_MAX_RELATION_KIND_BYTES = 32
export const PIN_MAX_NOTE_BYTES = 120
export const PIN_MAX_ID_BYTES = 64
export const PIN_MAX_PINS = 32

export const ARCHIVE_STATUSES = ['saved', 'pending', 'gap'] as const
export const ARCHIVE_CONFIDENCES = ['observed', 'inferred', 'unknown'] as const
export const ARCHIVE_VERBS = [
  'creates_file',
  'uses_shared_file',
  'modifies_file',
  'deletes_file',
] as const
export const ARCHIVE_FILE_STATES = ['present', 'deleted', 'unknown'] as const
export const ARCHIVE_REL_STATES = ['active', 'stale_deleted'] as const
export const ARCHIVE_PIN_STATES = ['active', 'expired', 'released'] as const
export const ARCHIVE_DIRECTIONS = ['both', 'in', 'out'] as const
export const ARCHIVE_EDGE_DIRECTIONS = ['in', 'out'] as const
export const ARCHIVE_OUTCOMES = ['normal', 'error'] as const

export type ArchiveStatus = (typeof ARCHIVE_STATUSES)[number]
export type ArchiveConfidence = (typeof ARCHIVE_CONFIDENCES)[number]
export type ArchiveVerb = (typeof ARCHIVE_VERBS)[number]
export type ArchiveFileState = (typeof ARCHIVE_FILE_STATES)[number]
export type ArchiveRelationState = (typeof ARCHIVE_REL_STATES)[number]
export type ArchivePinState = (typeof ARCHIVE_PIN_STATES)[number]
export type ArchiveDirection = (typeof ARCHIVE_DIRECTIONS)[number]
export type ArchiveEdgeDirection = (typeof ARCHIVE_EDGE_DIRECTIONS)[number]
export type ArchiveOutcome = (typeof ARCHIVE_OUTCOMES)[number]

export type ArchiveValidationError = 'length' | 'range' | 'depth' | 'invalid_input'

export type ArchiveBuildResult<T> =
  | { ok: true; request: T }
  | { ok: false; code: ArchiveValidationError }

export type ArchiveReply<T> =
  | { ok: true; result: T }
  | { ok: false; code: string; current_revision?: number }

export type AppsListRequest = {
  action: 'apps_list'
  text?: string
  confidence?: ArchiveConfidence
  status?: ArchiveStatus
  min_unix_ns?: string
  max_unix_ns?: string
  cursor?: string
  limit: number
}

export type AppDetailRequest = {
  action: 'app_detail'
  app_id: string
  sessions_cursor?: string
  sessions_limit: number
  facts_limit: number
}

export type SharedFilesRequest = {
  action: 'shared_files'
  text?: string
  shared_only: boolean
  include_deleted: boolean
  cursor?: string
  limit: number
}

export type FileRelationsRequest = {
  action: 'file_relations'
  file_obj_id: string
  direction?: ArchiveDirection
  verb?: ArchiveVerb
  include_stale: boolean
  cursor?: string
  limit: number
}

export type PinListRequest = {
  action: 'pin_list'
}

export type PinPreviewRequest = {
  action: 'pin_preview'
  root_id: string
  depth: number
  relation_kinds: string[]
  min_unix_ns?: string
  max_unix_ns?: string
  expires_at_ns?: string
}

export type PinCreateRequest = {
  action: 'pin_create'
  expected_revision: number
  preview_hash: string
  root_id: string
  depth: number
  relation_kinds: string[]
  min_unix_ns?: string
  max_unix_ns?: string
  expires_at_ns?: string
  note?: string
}

export type PinReleaseRequest = {
  action: 'pin_release'
  expected_revision: number
  pin_id: string
}

export type PinInspectRequest = {
  action: 'pin_inspect'
  record_id: string
}

export type AppSummaryFacts = {
  primary_category: string
  primary_count: number
  primary_bytes: number
  highlight_change: string | null
}

export type AppArchiveItem = {
  app_id: string
  name: string
  package_id: string | null
  install_instance_id: string | null
  latest_version: string | null
  identity_confidence: ArchiveConfidence
  session_count: number
  active_sessions: number
  segment_count: number
  total_actions: number
  read_bytes: number
  write_bytes: number
  key_change_count: number
  exclusive_bytes: number
  shared_file_count: number
  shared_referenced_bytes: number
  first_seen_ns: string
  last_seen_ns: string
  status: ArchiveStatus
  pinned: boolean
  summary_facts: AppSummaryFacts
}

export type AppsListResult = {
  commit: string
  pending_included: boolean
  pending_count: number
  global_shared_file_count: number
  global_shared_logical_bytes: number
  global_shared_actual_bytes: number | null
  unauthorized_excluded: number
  next_cursor: string | null
  apps: AppArchiveItem[]
}

export type AppVersionRecord = {
  version: string
  first_seen_ns: string
  last_seen_ns: string
  evidence: string
}

export type AppArchiveProfile = {
  app_id: string
  name: string
  package_id: string | null
  install_instance_id: string | null
  volume_serial: string | null
  file_id_128: string | null
  identity_confidence: ArchiveConfidence
  evidence: string
  source: string
  versions: AppVersionRecord[]
  exclusive_bytes: number
  shared_referenced_bytes: number
  status: ArchiveStatus
  pinned: boolean
  active_pin_ids: string[]
}

export type AppSegmentItem = {
  segment_id: string
  window_start_ns: string
  window_end_ns: string
  monotonic_duration_ms: number
  action_category: string
  count: number
  read_bytes: number
  write_bytes: number
  outcome: ArchiveOutcome
  peak_or_delta: string | null
  is_amendment: boolean
  amendment_of: string | null
  policy_version: string
  precision_ns: string | null
  gap_reason: string | null
  overflow_ref_count: number
  status: ArchiveStatus
}

export type AppSessionItem = {
  session_id: string
  boot_id: string
  pid: number
  started_unix_ns: string
  ended_unix_ns: string | null
  monotonic_duration_ms: number
  sealed: boolean
  parent_session_id: string | null
  child_session_ids: string[]
  attribution_confidence: ArchiveConfidence
  evidence: string
  status: ArchiveStatus
  segments: AppSegmentItem[]
}

export type AppKeyFactItem = {
  fact_id: string
  event_type: string
  unix_ns: string
  source: string
  confidence: ArchiveConfidence
  evidence: string
  summary: string
  status: ArchiveStatus
}

export type AppFileLinkItem = {
  file_obj_id: string
  path: string
  verb: string
  direction: ArchiveEdgeDirection
  file_state: ArchiveFileState
  relation_state: ArchiveRelationState
  logical_bytes: number
  actual_bytes: number | null
  shared: boolean
  shared_app_count: number
  first_seen_ns: string
  last_seen_ns: string
  action_count: number
  source: string
  confidence: ArchiveConfidence
  evidence: string
}

export type AppDetailResult = {
  commit: string
  pending_included: boolean
  profile: AppArchiveProfile
  sessions_next_cursor: string | null
  sessions: AppSessionItem[]
  key_facts: AppKeyFactItem[]
  files: AppFileLinkItem[]
}

export type SharedFileItem = {
  file_obj_id: string
  path: string
  path_aliases: string[]
  volume_serial: string
  file_id_128: string
  lifecycle_gen: number
  logical_bytes: number
  actual_bytes: number | null
  file_state: ArchiveFileState
  deleted_at_ns: string | null
  runtime_hint: string | null
  app_count: number
  shared: boolean
  active_ref_count: number
  stale_ref_count: number
  status: ArchiveStatus
  pinned: boolean
}

export type SharedFilesResult = {
  commit: string
  pending_included: boolean
  global_shared_file_count: number
  global_shared_logical_bytes: number
  global_shared_actual_bytes: number | null
  unauthorized_excluded: number
  next_cursor: string | null
  files: SharedFileItem[]
}

export type SharedFileDetail = {
  file_obj_id: string
  path: string
  path_aliases: string[]
  volume_serial: string
  file_id_128: string
  lifecycle_gen: number
  logical_bytes: number
  actual_bytes: number | null
  file_state: ArchiveFileState
  deleted_at_ns: string | null
  runtime_hint: string | null
  source: string
  confidence: ArchiveConfidence
  evidence: string
  pinned: boolean
}

export type FileRelationItem = {
  rel_fact_id: string
  app_id: string
  app_name: string
  verb: string
  direction: ArchiveEdgeDirection
  source: string
  first_seen_ns: string
  last_seen_ns: string
  action_count: number
  state: ArchiveRelationState
  confidence: ArchiveConfidence
  evidence: string
  status: ArchiveStatus
}

export type FileRelationsResult = {
  commit: string
  pending_included: boolean
  file: SharedFileDetail
  next_cursor: string | null
  relations: FileRelationItem[]
}

export type PinRecord = {
  pin_id: string
  root_id: string
  root_kind: string
  root_label: string
  depth: number
  relation_kinds: string[]
  min_unix_ns: string | null
  max_unix_ns: string | null
  created_at_ns: string
  expires_at_ns: string | null
  released_at_ns: string | null
  state: ArchivePinState
  note: string
  locked_objects: number
  locked_relations: number
  locked_events: number
  locked_segments: number
  estimated_bytes: number
}

export type PinStoreView = {
  schema_version: 1
  revision: number
  persisted: boolean
  active_count: number
  expired_count: number
  released_count: number
  pins: PinRecord[]
}

export type PinSampleItem = {
  id: string
  kind: string
  label: string
  status: ArchiveStatus
  estimated_bytes: number
}

export type PinPreviewResult = {
  preview_hash: string
  root_id: string
  root_kind: string
  root_label: string
  depth: number
  matched_objects: number
  matched_relations: number
  matched_events: number
  matched_segments: number
  total_records: number
  saved_bytes: number
  pending_bytes: number
  estimated_bytes: number
  already_pinned_overlap: number
  truncated: boolean
  unauthorized_excluded: number
  cannot_recover_dropped: true
  does_not_grant_delete_or_capture: true
  sample_items: PinSampleItem[]
}

export type PinCreateResult = {
  created_pin_id: string
  store: PinStoreView
}

export type PinReleaseResult = {
  released_pin_id: string
  deleted_history_records: 0
  store: PinStoreView
}

export type PinInspectResult = {
  record_id: string
  pinned: boolean
  active_pin_ids: string[]
  nearest_expiry_ns: string | null
}

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v)

const hasControlChar = (s: string) => /\p{Cc}/u.test(s)
const byteLength = (s: string) => UTF8.encode(s).length

export function isCleanText(raw: unknown, maxBytes: number, allowEmpty = false): raw is string {
  if (typeof raw !== 'string') return false
  if (!allowEmpty && raw.length === 0) return false
  return !hasControlChar(raw) && byteLength(raw) <= maxBytes
}

export function isI64String(raw: unknown): raw is string {
  if (typeof raw !== 'string' || !/^(0|-?[1-9]\d{0,18})$/.test(raw)) return false
  try {
    const n = BigInt(raw)
    return n >= I64_MIN && n <= I64_MAX && n.toString() === raw
  } catch {
    return false
  }
}

export function isU64String(raw: unknown): raw is string {
  if (typeof raw !== 'string' || !/^(0|[1-9]\d{0,19})$/.test(raw)) return false
  try {
    const n = BigInt(raw)
    return n >= 0n && n <= U64_MAX && n.toString() === raw
  } catch {
    return false
  }
}

export function isHexString(raw: unknown, exactLen: number): raw is string {
  return typeof raw === 'string' && raw.length === exactLen && /^[0-9a-f]+$/i.test(raw)
}

export function isSafeNonNegInt(raw: unknown): raw is number {
  return typeof raw === 'number' && Number.isSafeInteger(raw) && raw >= 0
}

function isSafeIntIn(raw: unknown, min: number, max: number): raw is number {
  return isSafeNonNegInt(raw) && raw >= min && raw <= max
}

function isOneOf<T extends readonly string[]>(raw: unknown, allowed: T): raw is T[number] {
  return typeof raw === 'string' && allowed.includes(raw)
}

function isNullableString(raw: unknown): raw is string | null {
  return raw === null || typeof raw === 'string'
}

function isNullableI64(raw: unknown): raw is string | null {
  return raw === null || isI64String(raw)
}

function isNullableSafeNonNegInt(raw: unknown): raw is number | null {
  return raw === null || isSafeNonNegInt(raw)
}

function isStringArray(raw: unknown): raw is string[] {
  return Array.isArray(raw) && raw.every((item) => typeof item === 'string')
}

function isNonEmptyString(raw: unknown): raw is string {
  return typeof raw === 'string' && raw.length > 0
}

export function localMinuteToNs(raw: string, end: boolean): string | null | undefined {
  const trimmed = raw.trim()
  if (!trimmed) return null
  if (!/^\d{4}-\d\d-\d\dT\d\d:\d\d$/.test(trimmed)) return undefined
  const date = new Date(trimmed)
  const parts = [date.getFullYear(), date.getMonth() + 1, date.getDate(), date.getHours(), date.getMinutes()]
  if (!trimmed.split(/[-T:]/).every((value, i) => Number(value) === parts[i])) return undefined
  const ns = BigInt(date.getTime()) * 1_000_000n + (end ? 59_999_999_999n : 0n)
  return BigInt.asIntN(64, ns) === ns ? ns.toString() : undefined
}

function validateTimeRange(minNs?: string | null, maxNs?: string | null): 'ok' | 'range' {
  if (minNs !== undefined && minNs !== null && !isI64String(minNs)) return 'range'
  if (maxNs !== undefined && maxNs !== null && !isI64String(maxNs)) return 'range'
  if (minNs && maxNs && BigInt(minNs) > BigInt(maxNs)) return 'range'
  return 'ok'
}

function validateRelationKinds(kinds: readonly string[]): string[] | null {
  if (!Array.isArray(kinds) || kinds.length > PIN_MAX_RELATION_KINDS) return null
  const seen = new Set<string>()
  const out: string[] = []
  for (const item of kinds) {
    if (!isCleanText(item, PIN_MAX_RELATION_KIND_BYTES, false) || seen.has(item)) return null
    seen.add(item)
    out.push(item)
  }
  return out
}

export function buildAppsListRequest(input: {
  text?: string
  confidence?: string
  status?: string
  min_unix_ns?: string | null
  max_unix_ns?: string | null
  cursor?: string | null
  limit?: number
}): ArchiveBuildResult<AppsListRequest> {
  const limit = input.limit ?? 24
  if (!isSafeIntIn(limit, 1, ARCHIVE_MAX_LIMIT)) return { ok: false, code: 'invalid_input' }
  const text = input.text?.trim() ?? ''
  if (text && !isCleanText(text, ARCHIVE_MAX_TEXT_BYTES, false)) return { ok: false, code: 'length' }
  const cursor = input.cursor?.trim() ?? ''
  if (cursor && !isCleanText(cursor, ARCHIVE_MAX_CURSOR_BYTES, false)) return { ok: false, code: 'length' }
  const confidence = input.confidence?.trim() ?? ''
  if (confidence && !isOneOf(confidence, ARCHIVE_CONFIDENCES)) return { ok: false, code: 'invalid_input' }
  const status = input.status?.trim() ?? ''
  if (status && !isOneOf(status, ARCHIVE_STATUSES)) return { ok: false, code: 'invalid_input' }
  if (validateTimeRange(input.min_unix_ns, input.max_unix_ns) !== 'ok') return { ok: false, code: 'range' }
  const request: AppsListRequest = { action: 'apps_list', limit }
  if (text) request.text = text
  if (confidence) request.confidence = confidence as ArchiveConfidence
  if (status) request.status = status as ArchiveStatus
  if (input.min_unix_ns) request.min_unix_ns = input.min_unix_ns
  if (input.max_unix_ns) request.max_unix_ns = input.max_unix_ns
  if (cursor) request.cursor = cursor
  return { ok: true, request }
}

export function buildAppDetailRequest(input: {
  app_id: string
  sessions_cursor?: string | null
  sessions_limit?: number
  facts_limit?: number
}): ArchiveBuildResult<AppDetailRequest> {
  const sessions_limit = input.sessions_limit ?? 20
  const facts_limit = input.facts_limit ?? 20
  if (!isSafeIntIn(sessions_limit, 1, ARCHIVE_MAX_LIMIT) || !isSafeIntIn(facts_limit, 1, ARCHIVE_MAX_LIMIT)) {
    return { ok: false, code: 'invalid_input' }
  }
  const app_id = input.app_id.trim()
  if (!isCleanText(app_id, ARCHIVE_MAX_ID_BYTES, false)) return { ok: false, code: 'length' }
  const sessions_cursor = input.sessions_cursor?.trim() ?? ''
  if (sessions_cursor && !isCleanText(sessions_cursor, ARCHIVE_MAX_CURSOR_BYTES, false)) {
    return { ok: false, code: 'length' }
  }
  const request: AppDetailRequest = { action: 'app_detail', app_id, sessions_limit, facts_limit }
  if (sessions_cursor) request.sessions_cursor = sessions_cursor
  return { ok: true, request }
}

export function buildSharedFilesRequest(input: {
  text?: string
  shared_only?: boolean
  include_deleted?: boolean
  cursor?: string | null
  limit?: number
}): ArchiveBuildResult<SharedFilesRequest> {
  const limit = input.limit ?? 24
  const shared_only = input.shared_only ?? true
  const include_deleted = input.include_deleted ?? true
  if (typeof shared_only !== 'boolean' || typeof include_deleted !== 'boolean' || !isSafeIntIn(limit, 1, ARCHIVE_MAX_LIMIT)) {
    return { ok: false, code: 'invalid_input' }
  }
  const text = input.text?.trim() ?? ''
  if (text && !isCleanText(text, ARCHIVE_MAX_TEXT_BYTES, false)) return { ok: false, code: 'length' }
  const cursor = input.cursor?.trim() ?? ''
  if (cursor && !isCleanText(cursor, ARCHIVE_MAX_CURSOR_BYTES, false)) return { ok: false, code: 'length' }
  const request: SharedFilesRequest = { action: 'shared_files', shared_only, include_deleted, limit }
  if (text) request.text = text
  if (cursor) request.cursor = cursor
  return { ok: true, request }
}

export function buildFileRelationsRequest(input: {
  file_obj_id: string
  direction?: string
  verb?: string
  include_stale?: boolean
  cursor?: string | null
  limit?: number
}): ArchiveBuildResult<FileRelationsRequest> {
  const limit = input.limit ?? 24
  const include_stale = input.include_stale ?? true
  if (typeof include_stale !== 'boolean' || !isSafeIntIn(limit, 1, ARCHIVE_MAX_LIMIT)) {
    return { ok: false, code: 'invalid_input' }
  }
  const file_obj_id = input.file_obj_id.trim()
  if (!isCleanText(file_obj_id, ARCHIVE_MAX_ID_BYTES, false)) return { ok: false, code: 'length' }
  const direction = input.direction?.trim() ?? ''
  if (direction && !isOneOf(direction, ARCHIVE_DIRECTIONS)) return { ok: false, code: 'invalid_input' }
  const verb = input.verb?.trim() ?? ''
  if (verb && !isOneOf(verb, ARCHIVE_VERBS)) return { ok: false, code: 'invalid_input' }
  const cursor = input.cursor?.trim() ?? ''
  if (cursor && !isCleanText(cursor, ARCHIVE_MAX_CURSOR_BYTES, false)) return { ok: false, code: 'length' }
  const request: FileRelationsRequest = { action: 'file_relations', file_obj_id, include_stale, limit }
  if (direction) request.direction = direction as ArchiveDirection
  if (verb) request.verb = verb as ArchiveVerb
  if (cursor) request.cursor = cursor
  return { ok: true, request }
}

export function buildPinListRequest(): ArchiveBuildResult<PinListRequest> {
  return { ok: true, request: { action: 'pin_list' } }
}

export function buildPinPreviewRequest(input: {
  root_id: string
  depth: number
  relation_kinds: readonly string[]
  min_unix_ns?: string | null
  max_unix_ns?: string | null
  expires_at_ns?: string | null
}): ArchiveBuildResult<PinPreviewRequest> {
  const root_id = input.root_id.trim()
  if (!isCleanText(root_id, ARCHIVE_MAX_ID_BYTES, false)) return { ok: false, code: 'length' }
  if (!isSafeIntIn(input.depth, 0, PIN_MAX_DEPTH)) return { ok: false, code: 'depth' }
  const relation_kinds = validateRelationKinds(input.relation_kinds)
  if (!relation_kinds) return { ok: false, code: 'invalid_input' }
  if (validateTimeRange(input.min_unix_ns, input.max_unix_ns) !== 'ok') return { ok: false, code: 'range' }
  if (input.expires_at_ns !== undefined && input.expires_at_ns !== null && !isI64String(input.expires_at_ns)) {
    return { ok: false, code: 'range' }
  }
  const request: PinPreviewRequest = {
    action: 'pin_preview',
    root_id,
    depth: input.depth,
    relation_kinds,
  }
  if (input.min_unix_ns) request.min_unix_ns = input.min_unix_ns
  if (input.max_unix_ns) request.max_unix_ns = input.max_unix_ns
  if (input.expires_at_ns) request.expires_at_ns = input.expires_at_ns
  return { ok: true, request }
}

export function buildPinCreateRequest(input: {
  expected_revision: number
  preview_hash: string
  root_id: string
  depth: number
  relation_kinds: readonly string[]
  min_unix_ns?: string | null
  max_unix_ns?: string | null
  expires_at_ns?: string | null
  note?: string
}): ArchiveBuildResult<PinCreateRequest> {
  if (!isSafeNonNegInt(input.expected_revision)) return { ok: false, code: 'invalid_input' }
  const preview_hash = input.preview_hash.trim()
  if (!isHexString(preview_hash, 16)) return { ok: false, code: 'invalid_input' }
  const base = buildPinPreviewRequest(input)
  if (!base.ok) return base
  const note = input.note?.trim() ?? ''
  if (note && !isCleanText(note, PIN_MAX_NOTE_BYTES, false)) return { ok: false, code: 'length' }
  const request: PinCreateRequest = {
    action: 'pin_create',
    expected_revision: input.expected_revision,
    preview_hash,
    root_id: base.request.root_id,
    depth: base.request.depth,
    relation_kinds: base.request.relation_kinds,
  }
  if (base.request.min_unix_ns) request.min_unix_ns = base.request.min_unix_ns
  if (base.request.max_unix_ns) request.max_unix_ns = base.request.max_unix_ns
  if (base.request.expires_at_ns) request.expires_at_ns = base.request.expires_at_ns
  if (note) request.note = note
  return { ok: true, request }
}

export function buildPinReleaseRequest(input: {
  expected_revision: number
  pin_id: string
}): ArchiveBuildResult<PinReleaseRequest> {
  if (!isSafeNonNegInt(input.expected_revision)) return { ok: false, code: 'invalid_input' }
  const pin_id = input.pin_id.trim()
  if (!isCleanText(pin_id, PIN_MAX_ID_BYTES, false)) return { ok: false, code: 'length' }
  return { ok: true, request: { action: 'pin_release', expected_revision: input.expected_revision, pin_id } }
}

export function buildPinInspectRequest(input: { record_id: string }): ArchiveBuildResult<PinInspectRequest> {
  const record_id = input.record_id.trim()
  if (!isCleanText(record_id, ARCHIVE_MAX_ID_BYTES, false)) return { ok: false, code: 'length' }
  return { ok: true, request: { action: 'pin_inspect', record_id } }
}

export function parseAppsListResult(raw: unknown): AppsListResult | null {
  if (!isRecord(raw)) return null
  if (
    !isU64String(raw.commit) ||
    typeof raw.pending_included !== 'boolean' ||
    !isSafeNonNegInt(raw.pending_count) ||
    !isSafeNonNegInt(raw.global_shared_file_count) ||
    !isSafeNonNegInt(raw.global_shared_logical_bytes) ||
    !isNullableSafeNonNegInt(raw.global_shared_actual_bytes) ||
    !isSafeNonNegInt(raw.unauthorized_excluded) ||
    !isNullableString(raw.next_cursor) ||
    !Array.isArray(raw.apps)
  ) {
    return null
  }
  for (const app of raw.apps) {
    if (!isRecord(app) || !isRecord(app.summary_facts)) return null
    if (
      !isNonEmptyString(app.app_id) ||
      !isNonEmptyString(app.name) ||
      !isNullableString(app.package_id) ||
      !isNullableString(app.install_instance_id) ||
      !isNullableString(app.latest_version) ||
      !isOneOf(app.identity_confidence, ARCHIVE_CONFIDENCES) ||
      !isSafeNonNegInt(app.session_count) ||
      !isSafeNonNegInt(app.active_sessions) ||
      !isSafeNonNegInt(app.segment_count) ||
      !isSafeNonNegInt(app.total_actions) ||
      !isSafeNonNegInt(app.read_bytes) ||
      !isSafeNonNegInt(app.write_bytes) ||
      !isSafeNonNegInt(app.key_change_count) ||
      !isSafeNonNegInt(app.exclusive_bytes) ||
      !isSafeNonNegInt(app.shared_file_count) ||
      !isSafeNonNegInt(app.shared_referenced_bytes) ||
      !isI64String(app.first_seen_ns) ||
      !isI64String(app.last_seen_ns) ||
      BigInt(app.first_seen_ns) > BigInt(app.last_seen_ns) ||
      !isOneOf(app.status, ARCHIVE_STATUSES) ||
      typeof app.pinned !== 'boolean' ||
      typeof app.summary_facts.primary_category !== 'string' ||
      !isSafeNonNegInt(app.summary_facts.primary_count) ||
      !isSafeNonNegInt(app.summary_facts.primary_bytes) ||
      !isNullableString(app.summary_facts.highlight_change)
    ) {
      return null
    }
  }
  return raw as AppsListResult
}

export function parseAppDetailResult(raw: unknown): AppDetailResult | null {
  if (!isRecord(raw) || !isRecord(raw.profile)) return null
  if (
    !isU64String(raw.commit) ||
    typeof raw.pending_included !== 'boolean' ||
    !isNullableString(raw.sessions_next_cursor) ||
    !Array.isArray(raw.sessions) ||
    !Array.isArray(raw.key_facts) ||
    !Array.isArray(raw.files)
  ) {
    return null
  }
  const p = raw.profile
  if (
    !isNonEmptyString(p.app_id) ||
    !isNonEmptyString(p.name) ||
    !isNullableString(p.package_id) ||
    !isNullableString(p.install_instance_id) ||
    (p.volume_serial !== null && !isHexString(p.volume_serial, 16)) ||
    (p.file_id_128 !== null && !isHexString(p.file_id_128, 32)) ||
    !isOneOf(p.identity_confidence, ARCHIVE_CONFIDENCES) ||
    typeof p.evidence !== 'string' ||
    typeof p.source !== 'string' ||
    !Array.isArray(p.versions) ||
    !isSafeNonNegInt(p.exclusive_bytes) ||
    !isSafeNonNegInt(p.shared_referenced_bytes) ||
    !isOneOf(p.status, ARCHIVE_STATUSES) ||
    typeof p.pinned !== 'boolean' ||
    !isStringArray(p.active_pin_ids)
  ) {
    return null
  }
  for (const ver of p.versions) {
    if (
      !isRecord(ver) ||
      typeof ver.version !== 'string' ||
      !isI64String(ver.first_seen_ns) ||
      !isI64String(ver.last_seen_ns) ||
      BigInt(ver.first_seen_ns) > BigInt(ver.last_seen_ns) ||
      typeof ver.evidence !== 'string'
    ) {
      return null
    }
  }
  for (const sess of raw.sessions) {
    if (
      !isRecord(sess) ||
      !isNonEmptyString(sess.session_id) ||
      typeof sess.boot_id !== 'string' ||
      !isSafeNonNegInt(sess.pid) ||
      !isI64String(sess.started_unix_ns) ||
      !isNullableI64(sess.ended_unix_ns) ||
      (sess.ended_unix_ns !== null && BigInt(sess.ended_unix_ns) < BigInt(sess.started_unix_ns)) ||
      !isSafeNonNegInt(sess.monotonic_duration_ms) ||
      typeof sess.sealed !== 'boolean' ||
      !isNullableString(sess.parent_session_id) ||
      !isStringArray(sess.child_session_ids) ||
      !isOneOf(sess.attribution_confidence, ARCHIVE_CONFIDENCES) ||
      typeof sess.evidence !== 'string' ||
      !isOneOf(sess.status, ARCHIVE_STATUSES) ||
      !Array.isArray(sess.segments)
    ) {
      return null
    }
    for (const seg of sess.segments) {
      if (
        !isRecord(seg) ||
        !isNonEmptyString(seg.segment_id) ||
        !isI64String(seg.window_start_ns) ||
        !isI64String(seg.window_end_ns) ||
        BigInt(seg.window_end_ns) < BigInt(seg.window_start_ns) ||
        !isSafeNonNegInt(seg.monotonic_duration_ms) ||
        typeof seg.action_category !== 'string' ||
        !isSafeNonNegInt(seg.count) ||
        !isSafeNonNegInt(seg.read_bytes) ||
        !isSafeNonNegInt(seg.write_bytes) ||
        !isOneOf(seg.outcome, ARCHIVE_OUTCOMES) ||
        !isNullableString(seg.peak_or_delta) ||
        typeof seg.is_amendment !== 'boolean' ||
        !isNullableString(seg.amendment_of) ||
        typeof seg.policy_version !== 'string' ||
        !isNullableI64(seg.precision_ns) ||
        !isNullableString(seg.gap_reason) ||
        !isSafeNonNegInt(seg.overflow_ref_count) ||
        !isOneOf(seg.status, ARCHIVE_STATUSES)
      ) {
        return null
      }
    }
  }
  for (const fact of raw.key_facts) {
    if (
      !isRecord(fact) ||
      !isNonEmptyString(fact.fact_id) ||
      typeof fact.event_type !== 'string' ||
      !isI64String(fact.unix_ns) ||
      typeof fact.source !== 'string' ||
      !isOneOf(fact.confidence, ARCHIVE_CONFIDENCES) ||
      typeof fact.evidence !== 'string' ||
      typeof fact.summary !== 'string' ||
      !isOneOf(fact.status, ARCHIVE_STATUSES)
    ) {
      return null
    }
  }
  for (const file of raw.files) {
    if (
      !isRecord(file) ||
      !isNonEmptyString(file.file_obj_id) ||
      !isNonEmptyString(file.path) ||
      typeof file.verb !== 'string' ||
      !isOneOf(file.direction, ARCHIVE_EDGE_DIRECTIONS) ||
      !isOneOf(file.file_state, ARCHIVE_FILE_STATES) ||
      !isOneOf(file.relation_state, ARCHIVE_REL_STATES) ||
      !isSafeNonNegInt(file.logical_bytes) ||
      !isNullableSafeNonNegInt(file.actual_bytes) ||
      typeof file.shared !== 'boolean' ||
      !isSafeNonNegInt(file.shared_app_count) ||
      !isI64String(file.first_seen_ns) ||
      !isI64String(file.last_seen_ns) ||
      BigInt(file.first_seen_ns) > BigInt(file.last_seen_ns) ||
      !isSafeNonNegInt(file.action_count) ||
      typeof file.source !== 'string' ||
      !isOneOf(file.confidence, ARCHIVE_CONFIDENCES) ||
      typeof file.evidence !== 'string'
    ) {
      return null
    }
  }
  return raw as AppDetailResult
}

export function parseSharedFilesResult(raw: unknown): SharedFilesResult | null {
  if (!isRecord(raw)) return null
  if (
    !isU64String(raw.commit) ||
    typeof raw.pending_included !== 'boolean' ||
    !isSafeNonNegInt(raw.global_shared_file_count) ||
    !isSafeNonNegInt(raw.global_shared_logical_bytes) ||
    !isNullableSafeNonNegInt(raw.global_shared_actual_bytes) ||
    !isSafeNonNegInt(raw.unauthorized_excluded) ||
    !isNullableString(raw.next_cursor) ||
    !Array.isArray(raw.files)
  ) {
    return null
  }
  for (const item of raw.files) {
    if (
      !isRecord(item) ||
      !isNonEmptyString(item.file_obj_id) ||
      !isNonEmptyString(item.path) ||
      !isStringArray(item.path_aliases) ||
      !isHexString(item.volume_serial, 16) ||
      !isHexString(item.file_id_128, 32) ||
      !isSafeNonNegInt(item.lifecycle_gen) ||
      !isSafeNonNegInt(item.logical_bytes) ||
      !isNullableSafeNonNegInt(item.actual_bytes) ||
      !isOneOf(item.file_state, ARCHIVE_FILE_STATES) ||
      !isNullableI64(item.deleted_at_ns) ||
      !isNullableString(item.runtime_hint) ||
      !isSafeNonNegInt(item.app_count) ||
      typeof item.shared !== 'boolean' ||
      !isSafeNonNegInt(item.active_ref_count) ||
      !isSafeNonNegInt(item.stale_ref_count) ||
      !isOneOf(item.status, ARCHIVE_STATUSES) ||
      typeof item.pinned !== 'boolean'
    ) {
      return null
    }
  }
  return raw as SharedFilesResult
}

export function parseFileRelationsResult(raw: unknown): FileRelationsResult | null {
  if (!isRecord(raw) || !isRecord(raw.file)) return null
  if (
    !isU64String(raw.commit) ||
    typeof raw.pending_included !== 'boolean' ||
    !isNullableString(raw.next_cursor) ||
    !Array.isArray(raw.relations)
  ) {
    return null
  }
  const f = raw.file
  if (
    !isNonEmptyString(f.file_obj_id) ||
    !isNonEmptyString(f.path) ||
    !isStringArray(f.path_aliases) ||
    !isHexString(f.volume_serial, 16) ||
    !isHexString(f.file_id_128, 32) ||
    !isSafeNonNegInt(f.lifecycle_gen) ||
    !isSafeNonNegInt(f.logical_bytes) ||
    !isNullableSafeNonNegInt(f.actual_bytes) ||
    !isOneOf(f.file_state, ARCHIVE_FILE_STATES) ||
    !isNullableI64(f.deleted_at_ns) ||
    !isNullableString(f.runtime_hint) ||
    typeof f.source !== 'string' ||
    !isOneOf(f.confidence, ARCHIVE_CONFIDENCES) ||
    typeof f.evidence !== 'string' ||
    typeof f.pinned !== 'boolean'
  ) {
    return null
  }
  for (const rel of raw.relations) {
    if (
      !isRecord(rel) ||
      !isNonEmptyString(rel.rel_fact_id) ||
      !isNonEmptyString(rel.app_id) ||
      !isNonEmptyString(rel.app_name) ||
      typeof rel.verb !== 'string' ||
      !isOneOf(rel.direction, ARCHIVE_EDGE_DIRECTIONS) ||
      typeof rel.source !== 'string' ||
      !isI64String(rel.first_seen_ns) ||
      !isI64String(rel.last_seen_ns) ||
      BigInt(rel.first_seen_ns) > BigInt(rel.last_seen_ns) ||
      !isSafeNonNegInt(rel.action_count) ||
      !isOneOf(rel.state, ARCHIVE_REL_STATES) ||
      !isOneOf(rel.confidence, ARCHIVE_CONFIDENCES) ||
      typeof rel.evidence !== 'string' ||
      !isOneOf(rel.status, ARCHIVE_STATUSES)
    ) {
      return null
    }
  }
  return raw as FileRelationsResult
}

export function parsePinListResult(raw: unknown): PinStoreView | null {
  if (!isRecord(raw)) return null
  if (
    raw.schema_version !== 1 ||
    !isSafeNonNegInt(raw.revision) ||
    typeof raw.persisted !== 'boolean' ||
    !isSafeNonNegInt(raw.active_count) ||
    !isSafeNonNegInt(raw.expired_count) ||
    !isSafeNonNegInt(raw.released_count) ||
    !Array.isArray(raw.pins)
  ) {
    return null
  }
  for (const pin of raw.pins) {
    if (
      !isRecord(pin) ||
      !isNonEmptyString(pin.pin_id) ||
      !isNonEmptyString(pin.root_id) ||
      typeof pin.root_kind !== 'string' ||
      typeof pin.root_label !== 'string' ||
      !isSafeIntIn(pin.depth, 0, PIN_MAX_DEPTH) ||
      !isStringArray(pin.relation_kinds) ||
      !isNullableI64(pin.min_unix_ns) ||
      !isNullableI64(pin.max_unix_ns) ||
      (pin.min_unix_ns !== null && pin.max_unix_ns !== null && BigInt(pin.min_unix_ns) > BigInt(pin.max_unix_ns)) ||
      !isI64String(pin.created_at_ns) ||
      !isNullableI64(pin.expires_at_ns) ||
      !isNullableI64(pin.released_at_ns) ||
      !isOneOf(pin.state, ARCHIVE_PIN_STATES) ||
      typeof pin.note !== 'string' ||
      !isSafeNonNegInt(pin.locked_objects) ||
      !isSafeNonNegInt(pin.locked_relations) ||
      !isSafeNonNegInt(pin.locked_events) ||
      !isSafeNonNegInt(pin.locked_segments) ||
      !isSafeNonNegInt(pin.estimated_bytes)
    ) {
      return null
    }
  }
  return raw as PinStoreView
}

export function parsePinPreviewResult(raw: unknown): PinPreviewResult | null {
  if (!isRecord(raw)) return null
  if (
    !isHexString(raw.preview_hash, 16) ||
    !isNonEmptyString(raw.root_id) ||
    typeof raw.root_kind !== 'string' ||
    typeof raw.root_label !== 'string' ||
    !isSafeIntIn(raw.depth, 0, PIN_MAX_DEPTH) ||
    !isSafeNonNegInt(raw.matched_objects) ||
    !isSafeNonNegInt(raw.matched_relations) ||
    !isSafeNonNegInt(raw.matched_events) ||
    !isSafeNonNegInt(raw.matched_segments) ||
    !isSafeNonNegInt(raw.total_records) ||
    !isSafeNonNegInt(raw.saved_bytes) ||
    !isSafeNonNegInt(raw.pending_bytes) ||
    !isSafeNonNegInt(raw.estimated_bytes) ||
    !isSafeNonNegInt(raw.already_pinned_overlap) ||
    typeof raw.truncated !== 'boolean' ||
    !isSafeNonNegInt(raw.unauthorized_excluded) ||
    raw.cannot_recover_dropped !== true ||
    raw.does_not_grant_delete_or_capture !== true ||
    !Array.isArray(raw.sample_items)
  ) {
    return null
  }
  for (const item of raw.sample_items) {
    if (
      !isRecord(item) ||
      !isNonEmptyString(item.id) ||
      typeof item.kind !== 'string' ||
      typeof item.label !== 'string' ||
      !isOneOf(item.status, ARCHIVE_STATUSES) ||
      !isSafeNonNegInt(item.estimated_bytes)
    ) {
      return null
    }
  }
  return raw as PinPreviewResult
}

export function parsePinCreateResult(raw: unknown): PinCreateResult | null {
  if (!isRecord(raw)) return null
  if (!isNonEmptyString(raw.created_pin_id)) return null
  const store = parsePinListResult(raw.store)
  if (!store) return null
  return { created_pin_id: raw.created_pin_id, store }
}

export function parsePinReleaseResult(raw: unknown): PinReleaseResult | null {
  if (!isRecord(raw)) return null
  if (!isNonEmptyString(raw.released_pin_id) || raw.deleted_history_records !== 0) return null
  const store = parsePinListResult(raw.store)
  if (!store) return null
  return { released_pin_id: raw.released_pin_id, deleted_history_records: 0, store }
}

export function parsePinInspectResult(raw: unknown): PinInspectResult | null {
  if (!isRecord(raw)) return null
  if (
    !isNonEmptyString(raw.record_id) ||
    typeof raw.pinned !== 'boolean' ||
    !isStringArray(raw.active_pin_ids) ||
    !isNullableI64(raw.nearest_expiry_ns)
  ) {
    return null
  }
  return raw as PinInspectResult
}

export function parseArchiveReply<T>(
  raw: unknown,
  parser: (value: unknown) => T | null,
): ArchiveReply<T> {
  if (!isRecord(raw) || typeof raw.ok !== 'boolean') {
    return { ok: false, code: 'invalid_response' }
  }
  if (raw.ok) {
    const parsed = parser(raw.result)
    return parsed ? { ok: true, result: parsed } : { ok: false, code: 'invalid_response' }
  }
  const code = typeof raw.code === 'string' && raw.code.length > 0 ? raw.code : 'unavailable'
  if (code === 'revision_conflict') {
    if (!isSafeNonNegInt(raw.current_revision)) {
      return { ok: false, code: 'invalid_response' }
    }
    return { ok: false, code, current_revision: raw.current_revision }
  }
  return { ok: false, code }
}

export function formatArchiveBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || !Number.isFinite(bytes) || bytes < 0) return '—'
  if (bytes < 1024) return `${bytes} B`
  const units = ['KiB', 'MiB', 'GiB', 'TiB']
  let value = bytes / 1024
  let idx = 0
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024
    idx += 1
  }
  return `${value.toFixed(value >= 10 ? 1 : 2)} ${units[idx]}`
}

export function formatArchiveTime(rawNs: string, zh: boolean): string {
  if (!isI64String(rawNs)) return rawNs
  const ns = BigInt(rawNs)
  const fraction = ((ns % 1_000_000_000n) + 1_000_000_000n) % 1_000_000_000n
  const ms = (ns - fraction) / 1_000_000n
  const msNumber = Number(ms)
  const date = new Date(msNumber)
  if (!Number.isFinite(date.getTime())) return `${rawNs} ns`
  return (
    date.toLocaleString(zh ? 'zh-CN' : 'en', {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
      hourCycle: 'h23',
    }) +
    '.' +
    fraction.toString().padStart(9, '0')
  )
}

export function formatAppSummaryLines(app: AppArchiveItem, zh: boolean): [string, string | null] {
  const { summary_facts: sf } = app
  const category = sf.primary_category || (zh ? '活动' : 'activity')
  const line1 = zh
    ? `${app.session_count} 个会话 · ${app.segment_count} 段 · ${category} ${sf.primary_count} 次（读 ${formatArchiveBytes(app.read_bytes)} / 写 ${formatArchiveBytes(app.write_bytes)}）`
    : `${app.session_count} sessions · ${app.segment_count} segments · ${category} ${sf.primary_count} actions (read ${formatArchiveBytes(app.read_bytes)} / write ${formatArchiveBytes(app.write_bytes)})`

  const parts: string[] = []
  if (app.key_change_count > 0) {
    parts.push(zh ? `${app.key_change_count} 处关键变更` : `${app.key_change_count} key changes`)
  }
  if (app.shared_file_count > 0) {
    parts.push(
      zh
        ? `引用 ${app.shared_file_count} 个共享文件（${formatArchiveBytes(app.shared_referenced_bytes)}，全局仅计一次）`
        : `${app.shared_file_count} shared files (${formatArchiveBytes(app.shared_referenced_bytes)}, counted once globally)`,
    )
  }
  if (sf.highlight_change) {
    parts.push(zh ? `重点：${sf.highlight_change}` : `Highlight: ${sf.highlight_change}`)
  }
  return [line1, parts.length > 0 ? parts.join(' · ') : null]
}

export function formatSharedSingleCountNote(
  sharedFileCount: number,
  logicalBytes: number,
  actualBytes: number | null,
  zh: boolean,
): string {
  const logical = formatArchiveBytes(logicalBytes)
  const actual = actualBytes === null ? (zh ? '实际占用未知' : 'actual size unavailable') : formatArchiveBytes(actualBytes)
  return zh
    ? `全局共 ${sharedFileCount} 个共享文件：逻辑占用 ${logical}（实际 ${actual}），多应用共用按物理文件身份去重，全局仅计一次。`
    : `${sharedFileCount} shared files globally: ${logical} logical (${actual} actual), deduplicated by physical file identity and counted once.`
}

export function archiveStatusLabel(status: ArchiveStatus, zh: boolean): string {
  switch (status) {
    case 'saved': return zh ? '已落盘' : 'Saved'
    case 'pending': return zh ? '待提交缓冲' : 'Pending'
    case 'gap': return zh ? '存在缺口' : 'Gap'
  }
}

export function archiveConfidenceLabel(confidence: ArchiveConfidence, zh: boolean): string {
  switch (confidence) {
    case 'observed': return zh ? '实测身份' : 'Observed'
    case 'inferred': return zh ? '推断' : 'Inferred'
    case 'unknown': return zh ? '未知' : 'Unknown'
  }
}

export function archiveErrorMessage(code: string, zh: boolean, currentRevision?: number): string {
  switch (code) {
    case 'length':
      return zh
        ? '输入过长或包含控制字符。请检查关键词（128 字节）、标识/游标（256 字节）或备注（120 字节）。'
        : 'Input is too long or contains control characters. Check search text (128 B), IDs/cursors (256 B), or note (120 B).'
    case 'range':
      return zh
        ? '时间范围无效。请确保时间为合法值且结束时间不早于开始时间。'
        : 'Invalid time range. Check the timestamps and ensure the end is not earlier than the start.'
    case 'depth':
      return zh
        ? '固定保护遍历深度必须为 0 到 3 之间的整数。'
        : 'Pin traversal depth must be an integer between 0 and 3.'
    case 'invalid_input':
      return zh
        ? '请求参数不符合规范。请核对筛选条件、分页上限或修订号后重试。'
        : 'Request parameters are invalid. Check filters, limits, or revision and retry.'
    case 'unavailable':
      return zh
        ? '当前工作区未就绪或为空工作区。请先在设置中选择可用存储目录，当前操作不会写入任何文件。'
        : 'Workspace is unavailable or empty. Choose a storage folder in Settings first; no files were written.'
    case 'locked':
      return zh
        ? '保险库已锁定。请先在设置中解锁保险库再查看或管理归档。'
        : 'The vault is locked. Unlock the vault in Settings before viewing or managing archives.'
    case 'permission_denied':
      return zh
        ? '该对象或关联超出当前采集范围，已被拒绝访问。请在设置中核对范围。'
        : 'This object or link is outside the current collection scope. Check scope in Settings.'
    case 'not_found':
      return zh
        ? '未找到对应档案、共享文件或固定保护记录。请刷新列表。'
        : 'The requested archive, shared file, or pin record was not found. Refresh the list.'
    case 'revision_conflict':
      return zh
        ? `固定保护列表已被其他操作更新${currentRevision !== undefined ? `（当前修订 #${currentRevision}）` : ''}。请刷新后重新确认。`
        : `The pin list changed concurrently${currentRevision !== undefined ? ` (current revision #${currentRevision})` : ''}. Refresh and confirm again.`
    case 'stale_preview':
      return zh
        ? '自上次只读预览以来记录已变化，预览哈希已失效。请重新生成预览后再确认。'
        : 'Records changed since the read-only preview was generated. Run a fresh preview before confirming.'
    case 'unsupported_version':
      return zh
        ? '检测到不受支持的 pins.json 版本。为保护现有数据已拒绝覆盖，请升级程序后再操作。'
        : 'Unsupported pins.json schema version detected. Overwrite was refused to protect existing data.'
    case 'resource_limit':
      return zh
        ? '已达到固定保护数量上限（最多 32 条）或 60 KiB 存储预算上限，未写入任何数据。请先解除旧保护。'
        : 'Pin count limit (max 32) or 60 KiB control-file budget reached. Nothing was written; release older pins first.'
    case 'busy':
      return zh
        ? '工作区正忙，请稍后重试。'
        : 'The workspace is busy. Try again shortly.'
    default:
      return zh
        ? '读取或处理归档响应失败。请检查工作区状态并重试。'
        : 'Unable to read or verify archive response. Check workspace status and retry.'
  }
}
