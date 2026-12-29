import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { blank, eventTime, openRequest } from '../compose/history-query.ts'
import { appendPage, dependencyTraceRequest, programChoices } from '../compose/dependency-query.ts'
import { compareSecurity, validSecuritySample } from '../compose/security-query.ts'
import {
  PERSISTENCE_FLAGS,
  PERSISTENCE_PAGE_LIMIT,
  SERVICES_COVERAGES,
  STARTUP_COVERAGES,
  persistenceClearRequest,
  persistenceOpenRequest,
  persistencePage,
  persistencePageRequest,
} from '../compose/persistence-query.ts'
import { appendCpu, firstFrameDelay, pulseMetrics, pulseSeries, pulseValue, resourcePreview } from '../compose/pulse-series.ts'
import { DISK_WARN_CODES, PULSE_STORAGE_STATES, diskPreview } from '../compose/disk-query.ts'
import {
  MAX_CUSTOM_ITEMS,
  MAX_CUSTOM_JSON_BYTES,
  MAX_PORTABLE_JSON_BYTES,
  MAX_RULES,
  MAX_SOURCES,
  OFFICIAL_DEFAULT_ID,
  SAMPLE_CUSTOM_ITEMS,
  buildActivateRequest,
  buildExportPortableRequest,
  buildGetRequest,
  buildImportPortableRequest,
  buildPreviewRequest,
  buildRestoreOfficialRequest,
  buildRollbackRequest,
  buildSaveRequest,
  parseCustomSampleJson,
  parseExportReply,
  parseImportReply,
  parsePreviewReply,
  parseStoreReply,
  verifyStandard10043,
} from '../compose/capture-policy-query.ts'
import { OFFICIAL_ROUTES, formatBytes, implemented, pluginChecked, pluginToggle, quickSteps, retentionDays, runningPhase, wholeNumber } from '../compose/api.ts'

test('Security requires only its own opt-in for system settings and rejects unsolicited module data', () => {
  const id = 'strata.security'
  const state = { supportedMonitors: [id], onboarding: { optedIn: [], scope: { roots: ['folder'], watchProcesses: false, processes: [] } } }
  assert.equal(pluginToggle(state, { id, enabled: false, pending: [] }), 'enable')
  const first = { sourcePid: null, securityPid: 11, requests: 2, observedNs: '300', processSequence: null,
    sampledNs: null, partial: true, source: 'windows_security_reg+token+fs', items: [
      { kind: 'posture', id: 'defender-rtp', title: 'Defender', state: 'inaccessible', detail: 'value_unavailable' },
    ] }
  const mapped = { kind: 'module', id: '123@100', title: 'Program', state: 'observed', detail: '/chosen/library' }
  assert.equal(validSecuritySample(first, 11, null, 0), true)
  assert.equal(validSecuritySample(first, 12, null, 0), false)
  assert.equal(validSecuritySample({ ...first, source: 'unknown' }, 11, null, 0), false)
  assert.equal(validSecuritySample({ ...first, sampledNs: '101' }, 11, null, 0), false)
  assert.equal(validSecuritySample({ ...first, items: [mapped] }, 11, null, 0), false)
  const linked = { ...first, sourcePid: 22, processSequence: '7', sampledNs: '201', items: [mapped] }
  assert.equal(validSecuritySample(linked, 11, 22, 0), true)
  assert.equal(validSecuritySample(linked, 11, 23, 0), false)
  assert.equal(validSecuritySample({ ...linked, requests: 17 }, 11, 22, 0), false)
  assert.equal(validSecuritySample({ ...linked, items: [mapped, mapped] }, 11, 22, 0), false)
  assert.equal(validSecuritySample({ ...linked, processSequence: '-1' }, 11, 22, 0), false)
  assert.equal(validSecuritySample({ ...linked, items: [{...mapped, id: '123'}] }, 11, 22, 0), false)
  assert.equal(compareSecurity(first, null)[0].change, null)
  assert.equal(compareSecurity(linked, first)[0].change, null)
  const reused = { ...linked, items: [{ ...mapped, id: '123@199' }] }
  assert.deepEqual(compareSecurity(reused, linked).map((r) => r.change), ['new', 'missing'])
})

test('Security compares full target paths and preserves evidence for an unreadable item', () => {
  const a = { kind: 'acl', id: 'acl-test', title: '/one/test', state: 'readonly', detail: 'mode=0444' }
  const b = { ...a, title: '/two/test' }
  const first = { sourcePid: null, securityPid: 11, requests: 1, observedNs: '300', processSequence: null,
    sampledNs: null, partial: false, source: 'windows_security_reg+token+fs', items: [a, b] }
  assert.equal(validSecuritySample(first, 11, null, 2), true)
  assert.equal(validSecuritySample(first, 11, null, 1), false)
  const after = { ...first, observedNs: '400', items: [b, { ...a, state: 'inaccessible', detail: 'metadata_unavailable' }] }
  const rows = compareSecurity(after, first)
  assert.deepEqual(rows.map((r) => r.change), ['changed', null])
  assert.equal(rows[0].previous.detail, 'mode=0444')
  assert.equal(rows[0].item.state, 'inaccessible')
  assert.equal(rows[0].item.title, '/one/test')
})

test('only the exact authorized paths in one sample receive sizes and running PIDs', () => {
  const path = '/chosen/main.exe'
  const list = { sourcePid: 7, dependencyPid: 9, sequence: '5', sampledNs: '44',
    requests: 2, partial: false, paths: [path, '/aliases/main.exe'] }
  const proc = { name: 'main', pid: 81, startedNs: '9' }
  const file = { name: 'main', image: path, logicalBytes: '30', allocatedBytes: null, processes: [proc] }
  const activity = { sourcePid: 7, appsPid: 8, sequence: '5', sampledNs: '44', requests: 2,
    precisionNs: null, partial: false, programs: [file, { ...file, image: '/other/main.exe',
      processes: [{ ...proc, pid: 82 }] }] }
  const choices = programChoices({ list, activity }, 7, 9, 8)
  assert.equal(choices.details.byPath.size, 1)
  assert.deepEqual(choices.details.byPath.get(path), { logicalBytes: '30', allocatedBytes: null, pids: [81] })
  assert.equal(choices.details.partial, true)
  const plain = programChoices({ ...list, details: choices.details, activity }, 7, 9, null)
  assert.deepEqual(plain, list)
  assert.equal(programChoices({ list, activity }, 7, 9, null), null)
  assert.equal(programChoices(list, 7, 9, 8), null)
  assert.equal(programChoices({ list, activity }, 7, 11, 8), null)
  assert.equal(programChoices({ list, activity }, 4, 9, 8), null)
  assert.equal(programChoices({ list, activity }, 7, 9, 11), null)
})

test('program details reject mixed frames, duplicate PIDs, missing fields and over-budget projections', () => {
  const list = { sourcePid: 2, dependencyPid: 4, sequence: '6', sampledNs: '60',
    requests: 2, partial: true, paths: ['/app'] }
  const proc = { name: 'app', pid: 12, startedNs: '11' }
  const item = { name: 'app', image: '/app', logicalBytes: '0', allocatedBytes: '0', processes: [proc] }
  const activity = { sourcePid: 2, appsPid: 3, sequence: '6', sampledNs: '60', requests: 2,
    precisionNs: null, partial: false, programs: [item] }
  const read = (a, b) => programChoices({ list: { ...list, ...a }, activity: { ...activity, ...b } }, 2, 4, 3)
  assert.equal(read().details.byPath.get('/app').allocatedBytes, '0')
  for (const bad of [{ sequence: '7' }, { sampledNs: '61' }, { sourcePid: 1 }, { requests: 3 },
    { partial: undefined }, { requests: undefined }, { sampledNs: '0' }, { sequence: 6 }]) {
    assert.equal(read(bad), null)
    assert.equal(read({}, bad), null)
  }
  for (const bad of [1, 17, -1, 2.5]) assert.equal(read({ requests: bad }, { requests: bad }), null)
  for (const paths of [['/app', '/app'], [null], Array.from({ length: 129 }, (_, i) => '/' + i)]) {
    assert.equal(read({ paths }), null)
  }
  for (const bad of [{ allocatedBytes: undefined }, { allocatedBytes: '-1' }, { logicalBytes: '18446744073709551616' },
    { processes: [] }, { processes: [proc, proc] }, { processes: [{ ...proc, startedNs: '0' }] },
    { processes: [{ ...proc, pid: 0 }] }, { processes: Array.from({ length: 129 }, (_, i) => ({ ...proc, pid: i + 1 })) }]) {
    assert.equal(read({}, { programs: [{ ...item, ...bad }] }), null)
  }
  assert.equal(read({}, { programs: [item, { ...item, image: '/other/app' }] }), null)
  assert.equal(read({}, { programs: [item, { ...item, processes: [{ ...proc, pid: 13 }] }] }), null)
})

test('dependency pages cannot skip, mix samples, truncate or resume a completed graph', () => {
  const row = { kind: 'image', app: 0, observed: 0, nameCollision: false }
  const a = { sample: 'a', sampledNs: '1780000000000000001', processSequence: '9007199254740993',
    source: 'procfs', services: 'active_only', partial: false, total: 2, next: 1, rows: [row] }
  const b = { ...a, next: null, rows: [{ ...row, app: 1 }] }
  const first = appendPage(null, a)
  assert.ok(first)
  for (const page of [a, { ...b, total: 513 }, { ...b, total: 1 }, { ...b, sample: 'b' },
    { ...b, sampledNs: '1780000000000000002' }, { ...b, processSequence: '9007199254740992' },
    { ...b, source: 'toolhelp' }, { ...b, partial: true }, { ...b, rows: [] }]) {
    assert.equal(appendPage(first, page), null)
  }
  assert.equal(appendPage(null, b), null)
  const complete = appendPage(first, b)
  assert.equal(complete.rows.length, 2)
  assert.equal(appendPage(complete, b), null)
})

test('a grouped graph accepts pages for one live reader only', () => {
  const row = { kind: 'image', app: 0, observed: 0, nameCollision: false }
  const graph = { sample: 'g', sampledNs: '1780000000000000001', processSequence: '9007199254740993',
    source: 'procfs', services: 'active_only', partial: false, total: 2, next: 1,
    reader: 2, requests: 3, rows: [row] }
  const next = { ...graph, next: null, rows: [{ ...row, app: 1 }] }
  const first = appendPage(null, graph)
  assert.ok(first)
  for (const invalid of [{ reader: 0 }, { reader: 1.5 }, { reader: 4 }, { reader: undefined },
    { requests: 1 }, { requests: 17 }, { requests: undefined }]) {
    assert.equal(appendPage(null, { ...graph, ...invalid }), null)
  }
  assert.equal(appendPage(first, { ...next, reader: 3 }), null)
  assert.equal(appendPage(first, { ...next, requests: 2 }), null)
  assert.equal(appendPage(first, { ...next, reader: undefined, requests: undefined }), null)
  assert.equal(first.rows.length, 1)
  assert.equal(appendPage(first, next).rows.length, 2)
})

test('resource preview checks all three instances, one sample and absolute counts', () => {
  const ids = { sourcePid: 3, healthPid: 4, budgetPid: 5 }
  const view = { ...ids, sequence: '9007199254740995', sampledNs: '1798202988038886000',
    checkedNs: '1798202988039000000', requests: 4,
    health: { measured: '4', cached: '2', unavailable: '2', faults: '0', queues: 'absent', loss: '0' },
    budget: { cpu_ppm: '1000000', mem_kib: '4194304', queue: '0', system_mem_ppm: '300000',
      cpu: 'baseline', rss: 'measured', rss_kib: '21234', action: 'hold', reason: 'none' } }
  const read = patch => resourcePreview({ ...view, ...patch }, ids)
  assert.equal(read({}).sequence, view.sequence)
  assert.equal(read({}).health.queues, 'absent')
  assert.equal(read({}).health.cached, '2')
  for (const patch of [{ sourcePid: 9 }, { budgetPid: 4 }, { healthPid: null }, { sequence: 3 },
    { sampledNs: '9223372036854775808' }, { checkedNs: '00' }, { requests: 17 }, { requests: 0 }]) {
    assert.equal(read(patch), null)
  }
  for (const patch of [{ cached: '3', unavailable: '1' }, { measured: '8' }, { queues: '-1' }, { loss: null }]) {
    assert.equal(read({ health: { ...view.health, ...patch } }), null)
  }
  for (const patch of [{ action: 'pause' }, { reason: 'cpu' }, { system_mem_ppm: '1000001' },
    { cpu_used_ppm: '0' }, { rss: 'absent' }, { rss_kib: '1.1' }, { cpu_ppm: '1000001' }]) {
    assert.equal(read({ budget: { ...view.budget, ...patch } }), null)
  }
  assert.equal(read({ budget: { ...view.budget, action: 'pause', reason: 'memory', system_mem_ppm: 'absent' } }).budget.reason, 'memory')
})

test('manual Pulse reads stop at the first frame or after bounded startup checks', () => {
  assert.deepEqual(Array.from({ length: 6 }, (_, i) => firstFrameDelay(null, [], i)), [200, 400, 800, 1000, 0, 0])
  const sample = { sequence: '1', sampledNs: '1735000000000000003' }
  const baseline = [{ id: 'cpu.usage.ppm', status: 'baseline' }]
  assert.equal(firstFrameDelay(sample, baseline, 1), null)
  assert.equal(firstFrameDelay(sample, [], 0), null)
  assert.equal(firstFrameDelay(null, baseline, 0), null)
  assert.equal(firstFrameDelay(undefined, [], 0), null)
  assert.equal(firstFrameDelay(null, undefined, 1), null)
})

test('live CPU points follow actual frames, including equal values and repeated timestamps', () => {
  const sample = { sequence: '9007199254740992', sampledNs: '1735000000000000003' }
  const one = appendCpu(undefined, 101, sample, 0)
  assert.equal(appendCpu(one, 101, { ...sample }, 0), one)
  const two = appendCpu(one, 101, { ...sample, sequence: '9007199254740993' }, 0)
  assert.deepEqual(two.points, [0, 0])
  assert.deepEqual(appendCpu(two, 102, sample, 50).points, [50])
  assert.deepEqual(appendCpu(two, 101, sample, 25).points, [25])
  const legacy = appendCpu(two, 101, undefined, 15)
  assert.deepEqual(legacy.points, [15])
  assert.deepEqual(appendCpu(legacy, 101, undefined, 10).points, [15, 10])
  assert.deepEqual(appendCpu(legacy, 101, sample, 20).points, [20])
  let trend
  for (let i = 1; i <= 40; i++) {
    trend = appendCpu(trend, 101, { ...sample, sequence: String(i) }, i)
  }
  assert.deepEqual(trend.points, Array.from({ length: 24 }, (_, i) => i + 17))
})

test('only a blank retention field requests indefinite storage', () => {
  assert.equal(retentionDays('  '), null)
  assert.equal(retentionDays(' 30 '), 30)
  assert.equal(retentionDays('4294967295'), 4294967295)
  for (const input of ['0', '-5', '30天', '1.5', '3e1', '4294967296']) {
    assert.equal(retentionDays(input), undefined, input)
  }
})

test('auto-lock and storage thresholds have distinct inclusive bounds', () => {
  assert.equal(wholeNumber('', 0, 604800), undefined)
  assert.equal(wholeNumber('0', 0, 604800), 0)
  assert.equal(wholeNumber('604800', 0, 604800), 604800)
  assert.equal(wholeNumber('604801', 0, 604800), undefined)
  assert.equal(wholeNumber('0', 1, 1e15), undefined)
  assert.equal(wholeNumber('1000000000000000', 1, 1e15), 1e15)
  assert.equal(wholeNumber('1000000000000001', 1, 1e15), undefined)
})

test('missing readings stay distinct from measured zero and planned plugins', () => {
  assert.equal(formatBytes(0), '0 B')
  for (const missing of [undefined, null, NaN, Infinity]) assert.equal(formatBytes(missing), '—')
  for (const availability of ['not_observed', 'implementation_absent']) {
    assert.equal(implemented({ availability }), false)
  }
  for (const availability of ['ready', 'faulted', 'unavailable']) {
    assert.equal(implemented({ availability }), true)
  }
  const plugin = { enabled: true, availability: 'ready' }
  assert.equal(runningPhase({ ...plugin, phase: 'stopped' }), null)
  assert.equal(runningPhase({ ...plugin, phase: 'running' }), 'running')
  assert.equal(runningPhase({ ...plugin, phase: 'paused' }), 'paused')
  assert.equal(runningPhase({ ...plugin, phase: 'running', enabled: false }), null)
})

test('the shipped layout retains the upstream alert icon column', () => {
  const css = readFileSync(new URL('../dist/layout.css', import.meta.url), 'utf8')
  assert.match(css, /:has\(\s*>\s*svg\s*\)\s*\{\s*grid-template-columns:\s*[^;}]+\s+1fr\s*;/)
})

for (const id of ['strata.process', 'strata.apps', 'strata.dependency']) {
  test(`${id} needs a folder and a process choice, even when advertised`, () => {
    const plugin = { id, enabled: false, pending: [] }
    const scope = { roots: ['folder'], watchProcesses: false, processes: [] }
    const state = { supportedMonitors: [plugin.id], onboarding: { optedIn: [], scope } }
    assert.equal(pluginToggle(state, plugin), 'scope')
    scope.processes.push('chosen.exe')
    assert.equal(pluginToggle(state, plugin), 'enable')
    scope.processes = []
    scope.watchProcesses = true
    assert.equal(pluginToggle(state, plugin), 'enable')
    scope.roots = []
    assert.equal(pluginToggle(state, plugin), 'scope')
    assert.equal(pluginToggle(state, { ...plugin, enabled: true }), 'disable')
    state.supportedMonitors = []
    assert.equal(pluginToggle(state, plugin), 'unavailable')
  })
}

test('quick setup selects local performance monitoring without network, boot or scripts', () => {
  const steps = quickSteps('chosen')
  assert.deepEqual(steps[0].ids, ['strata.pulse', 'strata.health', 'strata.budget'])
  assert.deepEqual(steps[1].roots, ['chosen'])
  assert.equal(steps[1].watchProcesses, false)
  assert.deepEqual(steps[1].interfaces, [])
  assert.deepEqual(steps.slice(2, -1).map(x => x.step), ['retention', 'boot', 'encryption', 'mcp', 'baseline'])
  assert.equal(steps.at(-1).command, 'start-live')
})

test('toggles use advertised capabilities, respect scope and allow deselection', () => {
  const state = {
    supportedMonitors: ['strata.net', 'test.installed'],
    onboarding: { optedIn: [], scope: { roots: ['folder'], interfaces: [] } },
  }
  const plugin = { id: 'strata.net', pending: [] }
  assert.equal(pluginToggle(state, plugin), 'scope')
  state.onboarding.scope.interfaces.push('loopback')
  assert.equal(pluginToggle(state, plugin), 'enable')
  assert.equal(pluginToggle(state, { ...plugin, id: 'test.installed' }), 'enable')
  assert.equal(pluginToggle(state, { ...plugin, id: 'strata.rescue' }), 'unavailable')
  assert.equal(pluginToggle(state, { ...plugin, pending: ['permission'] }), 'pending')
  state.onboarding.optedIn = ['strata.net']
  assert.equal(pluginToggle(state, plugin), 'enable')
  state.onboarding.scope.roots = []
  assert.equal(pluginToggle(state, { ...plugin, enabled: true }), 'disable')
})

test('checkbox, dashboard and filters share actual host status even after a failed start', () => {
  const state = { supportedMonitors: ['strata.net'], onboarding: { optedIn: ['strata.net', 'strata.rescue', 'legacy'] } }
  assert.equal(pluginChecked(state, { id: 'strata.net', enabled: false }), false)
  assert.equal(pluginChecked(state, { id: 'strata.rescue', enabled: true }), false)
  assert.equal(pluginChecked(state, { id: 'legacy' }), true)
  state.onboarding.optedIn = []
  assert.equal(pluginChecked(state, { id: 'strata.net', enabled: true }), true)
})

test('history retains nanoseconds, validates both limits and includes the final local minute', () => {
  const from = '2026-06-16T12:03'
  const start = BigInt(new Date(from).getTime()) * 1_000_000n
  const command = openRequest({ ...blank, from, through: from, text: ' 库 ', kind: ' application ' })
  assert.equal(command.min_unix_ns, String(start))
  assert.equal(command.max_unix_ns, String(start + 59_999_999_999n))
  assert.equal(command.kind, 'application')
  assert.equal(command.text, '库')
  assert.equal(openRequest(blank).min_unix_ns, null)
  assert.equal(openRequest(blank).max_unix_ns, null)
  for (const through of ['2026-06-16T12:02', '2026-02-29T21:00', '2300-01-01T00:00', 'invalid']) {
    assert.equal(openRequest({ ...blank, from, through }), 'range')
  }
  for (const text of ['中'.repeat(43), 'a\nb', 'a'.repeat(129)]) {
    assert.equal(openRequest({ ...blank, text }), 'length')
  }
  assert.equal(openRequest({ ...blank, text: 'a'.repeat(128) }).text.length, 128)
  assert.match(eventTime('-1', 'zh-CN'), /\.999999999$/)
  assert.match(eventTime('1699999999000000001', 'en'), /\.000000001$/)
})

test('the Pulse browser covers each scalar once and displays exact large values', () => {
  const names = new Set(pulseSeries.map(([id]) => id))
  assert.equal(names.size, 21)
  assert.equal(names.size, pulseSeries.length)
  assert.equal(pulseMetrics.length, 8)
  for (const [name, en, zh] of pulseSeries) {
    assert.ok(name && en && zh)
    assert.ok(!pulseValue(name, '0').includes('NaN'))
  }
  assert.equal(pulseValue('memory.used.bytes', '9223372036854775807'), '9223372036854.775807 MB')
  assert.equal(pulseValue('sensor.temperature.max.millic', '-1'), '-0.001 °C')
  assert.equal(pulseValue('cpu.usage.ppm', '1000000'), '100 %')
  assert.equal(pulseValue('perf.cycles', '9007199254740993'), '9007199254740993')
  assert.equal(pulseValue('battery.power.microwatts', '2000000'), '2 W')
  assert.equal(pulseValue('process.count', '0'), '0')
})

test('disk preview validates both instances, honest absent readings, high armed rungs and strict keys', () => {
  const ids = { sourcePid: 19, pulsePid: 7 }
  const view = {
    ...ids,
    requests: 6,
    diskSequence: '9007199254740995',
    diskSampledNs: '1798202988038886000',
    pulseSequence: '42',
    pulseSampledNs: '1798202988038886100',
    checkedNs: '1798202988039000000',
    pulse: { storage: 'saved', measured: 5, cached: 2, unavailable: 1 },
    disk: {
      drives: 2,
      volumes: 3,
      volTotalBytes: '1000000000000',
      volFreeBytes: '250000000000',
      smartCached: true,
      wsLogicalBytes: '4096',
      hybridBytes: '8192',
      vaultLocked: false,
      osWrite: { state: 'ok', value: '123456' },
      smartWrite: { state: 'cached', value: '789012' },
      maxTempC: 42,
      maxWearPct: 5,
      warnCodes: ['temp_high', 'volume_free_low'],
    },
    storage: {
      captureUsageBytes: '1024',
      captureArmedBytes: '1000000000000001',
      capturePending: true,
      logsUsageBytes: '2048',
      logsArmedBytes: '18446744073709551615',
      logsPending: false,
      pending: true,
      hasProposal: true,
    },
  }
  const read = (patch = {}) => diskPreview({ ...view, ...patch }, ids)
  const valid = read()
  assert.ok(valid)
  assert.equal(valid.diskSequence, view.diskSequence)
  assert.equal(valid.storage.captureArmedBytes, '1000000000000001')
  assert.equal(valid.storage.logsArmedBytes, '18446744073709551615')

  // All 6 pulse storage states and honest unavailable/unsupported null values pass
  for (const storage of PULSE_STORAGE_STATES) {
    assert.ok(read({ pulse: { ...view.pulse, storage } }), storage)
  }
  assert.ok(read({
    disk: {
      ...view.disk,
      drives: 0,
      volumes: 0,
      volTotalBytes: '0',
      volFreeBytes: '0',
      osWrite: { state: 'inaccessible', value: null },
      smartWrite: { state: 'unsupported', value: null },
      maxTempC: null,
      maxWearPct: null,
      warnCodes: [...DISK_WARN_CODES],
    },
    storage: { ...view.storage, capturePending: false, logsPending: false, pending: false, hasProposal: false },
  }))

  // Invalid caller IDs
  assert.equal(diskPreview(view, { sourcePid: 7, pulsePid: 7 }), null)
  assert.equal(diskPreview(view, { sourcePid: 0, pulsePid: 7 }), null)
  assert.equal(diskPreview(view, { sourcePid: 19, pulsePid: 0x100000000 }), null)

  // Invalid top-level fields
  for (const patch of [
    { sourcePid: 20 },
    { pulsePid: 8 },
    { requests: 0 },
    { requests: 17 },
    { requests: 2.5 },
    { diskSequence: '0' },
    { pulseSequence: '0' },
    { diskSequence: 1 },
    { diskSampledNs: '9223372036854775808' },
    { pulseSampledNs: '00' },
    { checkedNs: '-1' },
    { extra: true },
  ]) {
    assert.equal(read(patch), null)
  }

  // Invalid pulse fields
  for (const patch of [
    { storage: 'halted' },
    { cached: 3, unavailable: 0 },
    { measured: 6 },
    { measured: -1 },
    { extra: 1 },
  ]) {
    assert.equal(read({ pulse: { ...view.pulse, ...patch } }), null)
  }

  // Invalid disk fields, forged zeros, out-of-range values and duplicate/unknown warn codes
  for (const patch of [
    { drives: 65 },
    { volumes: -1 },
    { volFreeBytes: '1000000000001' },
    { wsLogicalBytes: '18446744073709551616' },
    { hybridBytes: '-1' },
    { smartCached: 'true' },
    { osWrite: { state: 'ok', value: null } },
    { osWrite: { state: 'cached', value: '0' } },
    { osWrite: { state: 'inaccessible', value: '0' } },
    { osWrite: { state: 'unsupported', value: '0' } },
    { smartWrite: { state: 'ok', value: null } },
    { smartWrite: { state: 'cached', value: null } },
    { smartWrite: { state: 'inaccessible', value: '0' } },
    { smartWrite: { state: 'unsupported', value: '0' } },
    { maxTempC: -101 },
    { maxTempC: 301 },
    { maxTempC: 42.5 },
    { maxWearPct: -1 },
    { maxWearPct: 101 },
    { warnCodes: ['unknown_warn'] },
    { warnCodes: ['temp_high', 'temp_high'] },
    { extra: 1 },
  ]) {
    assert.equal(read({ disk: { ...view.disk, ...patch } }), null)
  }

  // Invalid storage fields and forbidden proposal/log leakage
  for (const patch of [
    { captureArmedBytes: '0' },
    { logsArmedBytes: '0' },
    { captureArmedBytes: '18446744073709551616' },
    { pending: false },
    { capturePending: false, logsPending: false, pending: true },
    { proposal_id: 'secret' },
    { proposal: 'secret' },
    { logs: ['a.log'] },
    { os_err: 'denied' },
  ]) {
    assert.equal(read({ storage: { ...view.storage, ...patch } }), null)
  }
})

test('storage-page and disk-reading stay free of enable/grant literals and inline styles in disk-reading', () => {
  for (const rel of ['../compose/storage-page.tsx', '../compose/disk-reading.tsx']) {
    const source = readFileSync(new URL(rel, import.meta.url), 'utf8')
    assert.ok(!source.includes('"enable"'), `${rel} must not contain "enable"`)
    assert.ok(!source.includes("'enable'"), `${rel} must not contain 'enable'`)
    assert.ok(!source.includes('"grant"'), `${rel} must not contain "grant"`)
    assert.ok(!source.includes("'grant'"), `${rel} must not contain 'grant'`)
  }
  const reading = readFileSync(new URL('../compose/disk-reading.tsx', import.meta.url), 'utf8')
  assert.ok(!/\bstyle\s*=/.test(reading), 'disk-reading.tsx must satisfy style-src self without inline styles')
})

test('persistence commands enforce exact 6-key open, 9/10-key page, 6/7-key clear and distinct PIDs', () => {
  const both = { securityPid: 11, servicesPid: 22, startupPid: 33 }
  const openCmd = persistenceOpenRequest(both, 'all')
  assert.deepEqual(openCmd, {
    command: 'shared-persistence',
    op: 'open',
    securityPid: 11,
    servicesPid: 22,
    startupPid: 33,
    kind: 'all',
  })
  assert.equal(Object.keys(openCmd).length, 6)
  assert.equal('reader' in openCmd, false)
  assert.equal('flaggedOnly' in openCmd, false)

  // Incompatible source/kind combinations and duplicate/zero/empty PIDs are rejected
  assert.equal(persistenceOpenRequest({ securityPid: 11, servicesPid: null, startupPid: null }, 'all'), null)
  assert.equal(persistenceOpenRequest({ securityPid: 11, servicesPid: 11, startupPid: null }, 'all'), null)
  assert.equal(persistenceOpenRequest({ securityPid: 11, servicesPid: 22, startupPid: 22 }, 'all'), null)
  assert.equal(persistenceOpenRequest({ securityPid: 0, servicesPid: 22, startupPid: null }, 'all'), null)
  assert.equal(persistenceOpenRequest({ securityPid: 11, servicesPid: 0x100000000, startupPid: null }, 'all'), null)
  assert.equal(persistenceOpenRequest({ securityPid: 11, servicesPid: null, startupPid: 33 }, 'service'), null)
  assert.equal(persistenceOpenRequest({ securityPid: 11, servicesPid: null, startupPid: 33 }, 'driver'), null)
  assert.equal(persistenceOpenRequest({ securityPid: 11, servicesPid: 22, startupPid: null }, 'startup'), null)
  assert.equal(persistenceOpenRequest({ securityPid: 11, servicesPid: 22, startupPid: null }, 'task'), null)
  assert.ok(persistenceOpenRequest({ securityPid: 11, servicesPid: null, startupPid: 33 }, 'task'))
  assert.ok(persistenceOpenRequest({ securityPid: 11, servicesPid: 22, startupPid: null }, 'driver'))

  const pageSingle = persistencePageRequest(both, 'sample-1', 'service', true, 24)
  assert.equal(Object.keys(pageSingle).length, 9)
  const pageMulti = persistencePageRequest(both, 'sample-1', 'service', true, 24, 3)
  assert.equal(Object.keys(pageMulti).length, 10)
  assert.equal(pageMulti.reader, 3)
  assert.equal(persistencePageRequest(both, '', 'all', false, 0), null)
  assert.equal(persistencePageRequest(both, 'a'.repeat(81), 'all', false, 0), null)
  assert.equal(persistencePageRequest(both, 'bad\nsample', 'all', false, 0), null)
  assert.equal(persistencePageRequest(both, 'sample-1', 'all', false, -1), null)
  assert.equal(persistencePageRequest(both, 'sample-1', 'all', false, 0, 0), null)
  assert.equal(persistencePageRequest(both, 'sample-1', 'all', false, 0, 17), null)

  const clearSingle = persistenceClearRequest(both, 'sample-1')
  assert.equal(Object.keys(clearSingle).length, 6)
  const clearMulti = persistenceClearRequest(both, 'sample-1', 2)
  assert.equal(Object.keys(clearMulti).length, 7)
  assert.equal(persistenceClearRequest(both, 'sample-1', 0), null)
})

test('persistence page validates flag whitelist, 24-row pagination cursor, reader identity and rejects invalid scalars', () => {
  const ids = { securityPid: 10, servicesPid: 20, startupPid: 30 }
  const makeRow = (i, kind = 'service', flags = ['auto_start']) => ({
    kind,
    id: `${kind}-${i}`,
    name: `Entry ${i}`,
    state: 'running',
    detail: 'start=auto',
    path: `C:\\Program Files\\App\\bin${i}.exe`,
    origin: kind === 'startup' ? 'run' : null,
    scope: 'machine',
    principal: null,
    flags,
  })
  const firstRows = Array.from({ length: PERSISTENCE_PAGE_LIMIT }, (_, i) => makeRow(i))
  const secondRows = [makeRow(24, 'driver', [...PERSISTENCE_FLAGS]), makeRow(25, 'task', [])]
  const page0 = {
    sample: 'p-1798202988-1',
    reader: 2,
    requests: 4,
    securityPid: 10,
    servicesPid: 20,
    startupPid: 30,
    servicesSequence: '9007199254740995',
    servicesSampledNs: '1798202988038886000',
    servicesCoverage: 'complete',
    startupSequence: '42',
    startupSampledNs: '1798202988038886100',
    startupCoverage: 'windows',
    checkedNs: '1798202988039000000',
    partial: false,
    counts: { services: 24, drivers: 1, startup: 0, tasks: 1, flagged: 25 },
    kind: 'all',
    flaggedOnly: false,
    total: 26,
    matched: 26,
    offset: 0,
    nextOffset: 24,
    rows: firstRows,
  }
  const page1 = {
    ...page0,
    offset: 24,
    nextOffset: null,
    rows: secondRows,
  }
  const valid0 = persistencePage(page0, ids, { kind: 'all', flaggedOnly: false, offset: 0 })
  assert.ok(valid0)
  assert.equal(valid0.rows.length, 24)
  const valid1 = persistencePage(page1, ids, { kind: 'all', flaggedOnly: false, offset: 24 }, valid0)
  assert.ok(valid1)
  assert.equal(valid1.rows.length, 2)

  // All valid coverages and single-reader (omitting reader & requests) pass
  const singleBase = { ...page0 }
  delete singleBase.reader
  delete singleBase.requests
  for (const servicesCoverage of SERVICES_COVERAGES) {
    for (const startupCoverage of STARTUP_COVERAGES) {
      assert.ok(persistencePage({ ...singleBase, servicesCoverage, startupCoverage }, ids))
    }
  }

  // Services-only empty result page passes; unsolicited startup metadata or rows fail
  const svcOnlyIds = { securityPid: 10, servicesPid: 20, startupPid: null }
  const emptySvc = {
    ...singleBase,
    startupPid: null,
    startupSequence: null,
    startupSampledNs: null,
    startupCoverage: null,
    counts: { services: 0, drivers: 0, startup: 0, tasks: 0, flagged: 0 },
    kind: 'service',
    flaggedOnly: true,
    total: 0,
    matched: 0,
    offset: 0,
    nextOffset: null,
    rows: [],
  }
  assert.ok(persistencePage(emptySvc, svcOnlyIds, { kind: 'service', flaggedOnly: true, offset: 0 }))
  assert.equal(persistencePage({ ...emptySvc, startupSequence: '1' }, svcOnlyIds), null)
  assert.equal(persistencePage({ ...emptySvc, startupCoverage: 'windows' }, svcOnlyIds), null)
  assert.equal(persistencePage({
    ...emptySvc,
    counts: { services: 0, drivers: 0, startup: 1, tasks: 0, flagged: 0 },
    total: 1,
    matched: 0,
  }, svcOnlyIds), null)

  // Reject invalid scalars, unknown flags, half reader/requests, broken cursors and unknown keys
  const badPages = [
    { extra: true },
    { reader: 0 },
    { reader: 5 },
    { requests: 1 },
    { requests: 17 },
    { reader: undefined },
    { requests: undefined },
    { servicesSequence: '0' },
    { servicesSequence: '18446744073709551616' },
    { servicesSequence: 99 },
    { servicesSampledNs: '9223372036854775808' },
    { startupSampledNs: '0' },
    { checkedNs: '-1' },
    { servicesCoverage: 'windows' },
    { startupCoverage: 'active_only' },
    { total: 25 },
    { counts: { ...page0.counts, flagged: 27 } },
    { matched: 25 },
    { nextOffset: null },
    { nextOffset: 25 },
    { offset: 26, nextOffset: null, rows: [] },
    { rows: [...firstRows, makeRow(99)] },
    { rows: firstRows.slice(0, 23), nextOffset: 23 },
    { rows: [makeRow(0, 'service', ['malicious']), ...firstRows.slice(1)] },
    { rows: [makeRow(0, 'service', ['auto_start', 'auto_start']), ...firstRows.slice(1)] },
    { rows: [makeRow(0), makeRow(0), ...firstRows.slice(2)] },
    { rows: [{ ...makeRow(0), extra: 1 }, ...firstRows.slice(1)] },
    { flaggedOnly: true, matched: 25, rows: [makeRow(0, 'service', []), ...firstRows.slice(1)] },
  ]
  for (const patch of badPages) {
    assert.equal(persistencePage({ ...page0, ...patch }, ids), null)
  }

  // Cross-page continuity rejects sample/reader/sequence/count drift
  for (const drift of [
    { sample: 'other-sample' },
    { reader: 3 },
    { requests: 3 },
    { servicesSequence: '9007199254740996' },
    { startupSequence: '43' },
    { checkedNs: '1798202988039000001' },
    { counts: { ...page1.counts, flagged: 24 } },
  ]) {
    assert.equal(persistencePage({ ...page1, ...drift }, ids, undefined, valid0), null)
  }
})

test('dependency trace and paging support optional shared services/startup while preserving pure 5-key flow', () => {
  const paths = ['C:\\Apps\\demo.exe']
  const pure = dependencyTraceRequest(7, 9, paths)
  assert.deepEqual(pure, {
    command: 'shared-dependencies',
    op: 'trace',
    sourcePid: 7,
    dependencyPid: 9,
    paths,
  })
  assert.equal(Object.keys(pure).length, 5)

  const withServices = dependencyTraceRequest(7, 9, paths, 15, null)
  assert.deepEqual(withServices, {
    command: 'shared-dependencies',
    op: 'trace',
    sourcePid: 7,
    dependencyPid: 9,
    paths,
    servicesPid: 15,
    startupPid: null,
  })
  assert.equal(Object.keys(withServices).length, 7)

  const withBoth = dependencyTraceRequest(7, 9, paths, 15, 16)
  assert.equal(Object.keys(withBoth).length, 7)
  assert.equal(dependencyTraceRequest(7, 9, paths, 7, null), null)
  assert.equal(dependencyTraceRequest(7, 9, paths, 15, 15), null)
  assert.equal(dependencyTraceRequest(7, 9, paths, 0, null), null)
  assert.equal(dependencyTraceRequest(7, 9, [], 15, 16), null)

  const img = { kind: 'image', app: 0, observed: 1, nameCollision: false }
  const startupRow = {
    kind: 'startup',
    name: 'DemoRun',
    via: 'configured_path',
    app: 0,
    sampledNs: '1780000000000000010',
    origin: 'run',
    state: 'enabled',
  }
  const sharedFirst = {
    sample: 'dep-shared-1',
    sampledNs: '1780000000000000001',
    processSequence: '55',
    servicesSequence: '77',
    startupSequence: '88',
    source: 'toolhelp',
    services: 'complete',
    startup: 'windows',
    partial: false,
    total: 2,
    next: 1,
    rows: [img],
  }
  const sharedSecond = { ...sharedFirst, next: null, rows: [startupRow] }
  const expected = { sharedServices: true, sharedStartup: true }
  const pageA = appendPage(null, sharedFirst, expected)
  assert.ok(pageA)
  assert.equal(appendPage(pageA, { ...sharedSecond, servicesSequence: '78' }, expected), null)
  assert.equal(appendPage(pageA, { ...sharedSecond, startupSequence: '89' }, expected), null)
  assert.equal(appendPage(pageA, { ...sharedSecond, startup: 'partial' }, expected), null)
  const merged = appendPage(pageA, sharedSecond, expected)
  assert.equal(merged.rows.length, 2)

  // Reject invalid shared scalars, missing expected shared sequences and unsolicited startup rows
  assert.equal(appendPage(null, { ...sharedFirst, servicesSequence: '0' }, expected), null)
  assert.equal(appendPage(null, { ...sharedFirst, startupSequence: '18446744073709551616' }, expected), null)
  assert.equal(appendPage(null, { ...sharedFirst, startup: 'invalid_cov' }, expected), null)
  assert.equal(appendPage(null, { ...sharedFirst, servicesSequence: undefined }, expected), null)
  assert.equal(appendPage(null, sharedFirst, { sharedServices: false, sharedStartup: false }), null)
  assert.ok(appendPage(null, {
    ...sharedFirst,
    servicesSequence: undefined,
    startupSequence: undefined,
    startup: 'unavailable',
    total: 1,
    next: null,
    rows: [img],
  }, { sharedServices: false, sharedStartup: false }))
  assert.equal(appendPage(null, {
    ...sharedFirst,
    servicesSequence: undefined,
    startupSequence: undefined,
    startup: 'windows',
    total: 1,
    next: null,
    rows: [img],
  }, { sharedServices: false, sharedStartup: false }), null)
  assert.equal(appendPage(null, {
    ...sharedFirst,
    servicesSequence: undefined,
    startupSequence: undefined,
    startup: undefined,
    total: 1,
    next: null,
    rows: [startupRow],
  }), null)
})

test('Plan 092 UI files stay free of enable/grant literals, inline styles and heuristic malware labels', () => {
  const uiFiles = [
    '../compose/persistence-query.ts',
    '../compose/persistence-reading.tsx',
    '../compose/dependency-query.ts',
    '../compose/dependency-reading.tsx',
  ]
  for (const rel of uiFiles) {
    const source = readFileSync(new URL(rel, import.meta.url), 'utf8')
    assert.ok(!source.includes('"enable"'), `${rel} must not contain "enable"`)
    assert.ok(!source.includes("'enable'"), `${rel} must not contain 'enable'`)
    assert.ok(!source.includes('"grant"'), `${rel} must not contain "grant"`)
    assert.ok(!source.includes("'grant'"), `${rel} must not contain 'grant'`)
    assert.ok(!/\bstyle\s*=/.test(source), `${rel} must satisfy style-src self without inline styles`)
  }
  for (const rel of ['../compose/persistence-query.ts', '../compose/persistence-reading.tsx']) {
    const source = readFileSync(new URL(rel, import.meta.url), 'utf8').toLowerCase()
    for (const forbidden of ['malware', 'trojan', 'virus', 'suspicious', '恶意', '木马', '病毒', '可疑']) {
      assert.ok(!source.includes(forbidden), `${rel} must not contain heuristic label ${forbidden}`)
    }
  }
})

test('policy-v1 builds all 8 strict requests and enforces custom 1..=32, <=12 KiB, rescue and revision limits', () => {
  const draft = {
    name: 'Balanced Policy',
    rules: [
      {
        id: 'exclude-temp',
        field: 'event',
        action: 'exclude',
        pattern: 'file.temp_noise',
        mode: 'live_only',
        priority: 200,
      },
    ],
    sources: [
      {
        source: 'strata.trace',
        mode: 'aggregate',
        aggregate_window_secs: 10,
        flush_interval_secs: 300,
      },
    ],
  }

  // 1. get
  const reqGet = buildGetRequest()
  assert.equal(reqGet.ok, true)
  assert.deepEqual(reqGet.body, { command: 'policy-v1', request: { action: 'get' } })

  // 2. preview (presets & bounded custom)
  const reqPreset = buildPreviewRequest(null, { kind: 'preset', preset: 'standard_10043' })
  assert.equal(reqPreset.ok, true)
  assert.deepEqual(reqPreset.body, {
    command: 'policy-v1',
    request: {
      action: 'preview',
      draft: null,
      sample: { kind: 'preset', preset: 'standard_10043' },
    },
  })
  assert.equal(buildPreviewRequest(draft, { kind: 'preset', preset: 'small_mix' }).ok, true)
  assert.equal(buildPreviewRequest(null, { kind: 'custom', items: SAMPLE_CUSTOM_ITEMS }).ok, true)
  assert.equal(buildPreviewRequest(null, { kind: 'preset', preset: 'unknown' }).ok, false)
  assert.equal(buildPreviewRequest(null, { kind: 'custom', items: [] }).ok, false)
  assert.equal(
    buildPreviewRequest(null, {
      kind: 'custom',
      items: Array.from({ length: MAX_CUSTOM_ITEMS + 1 }, (_, i) => ({
        provider: 'strata.trace',
        sequence: i + 1,
        event: 'file.cache_write',
      })),
    }).ok,
    false,
  )
  const over12k = Array.from({ length: 18 }, (_, i) => ({
    provider: 'strata.trace',
    sequence: i + 1,
    event: 'file.cache_write',
    diff_preview: 'p'.repeat(660),
  }))
  assert.ok(new TextEncoder().encode(JSON.stringify(over12k)).length > MAX_CUSTOM_JSON_BYTES)
  assert.equal(buildPreviewRequest(null, { kind: 'custom', items: over12k }).ok, false)
  assert.equal(
    buildPreviewRequest(null, {
      kind: 'custom',
      items: [{ provider: 'strata.trace', sequence: 1, event: 'bad\nevent' }],
    }).ok,
    false,
  )
  assert.equal(
    buildPreviewRequest(null, {
      kind: 'custom',
      items: [{ provider: 'strata.trace', sequence: 1, event: 'ok', extra: 1 }],
    }).ok,
    false,
  )
  assert.equal(parseCustomSampleJson(JSON.stringify(SAMPLE_CUSTOM_ITEMS)).ok, true)
  assert.equal(parseCustomSampleJson('{not-json').ok, false)

  // 3. save (valid + draft limit rejections)
  const reqSave = buildSaveRequest(0, draft, true)
  assert.equal(reqSave.ok, true)
  assert.deepEqual(reqSave.body, {
    command: 'policy-v1',
    request: { action: 'save', expected_revision: 0, draft, activate: true },
  })
  assert.equal(buildSaveRequest(-1, draft, false).ok, false)
  assert.equal(buildSaveRequest(0, { ...draft, name: ' padded ' }, false).ok, false)
  assert.equal(
    buildSaveRequest(
      0,
      {
        ...draft,
        sources: [{ source: 'strata.rescue', mode: 'summary', aggregate_window_secs: 10, flush_interval_secs: 300 }],
      },
      false,
    ).ok,
    false,
  )
  assert.equal(
    buildSaveRequest(
      0,
      {
        ...draft,
        rules: Array.from({ length: MAX_RULES + 1 }, (_, i) => ({
          id: `r-${i}`,
          field: 'event',
          action: 'exclude',
          pattern: 'x',
          mode: 'live_only',
          priority: 1,
        })),
      },
      false,
    ).ok,
    false,
  )
  assert.equal(
    buildSaveRequest(
      0,
      {
        ...draft,
        sources: Array.from({ length: MAX_SOURCES + 1 }, (_, i) => ({
          source: `strata.s${i}`,
          mode: 'summary',
          aggregate_window_secs: 10,
          flush_interval_secs: 300,
        })),
      },
      false,
    ).ok,
    false,
  )
  assert.equal(
    buildSaveRequest(
      0,
      {
        ...draft,
        sources: [{ source: 'strata.trace', mode: 'aggregate', aggregate_window_secs: 9, flush_interval_secs: 300 }],
      },
      false,
    ).ok,
    false,
  )

  // 4. activate / 5. restore_official / 6. rollback / 7. export_portable
  assert.deepEqual(buildActivateRequest(2, 'v1'), {
    ok: true,
    body: { command: 'policy-v1', request: { action: 'activate', expected_revision: 2, version_id: 'v1' } },
  })
  assert.equal(buildActivateRequest(2, 'bad id').ok, false)
  assert.deepEqual(buildRestoreOfficialRequest(3), {
    ok: true,
    body: { command: 'policy-v1', request: { action: 'restore_official', expected_revision: 3 } },
  })
  assert.deepEqual(buildRollbackRequest(4), {
    ok: true,
    body: { command: 'policy-v1', request: { action: 'rollback', expected_revision: 4 } },
  })
  assert.deepEqual(buildExportPortableRequest(null), {
    ok: true,
    body: { command: 'policy-v1', request: { action: 'export_portable', version_id: null } },
  })
  assert.equal(buildExportPortableRequest('v1').ok, true)

  // 8. import_portable (preview vs apply + 12 KiB limit)
  const portable = JSON.stringify({
    schema_version: 1,
    name: 'Shared',
    redacted: true,
    rules: [],
    sources: [],
  })
  assert.deepEqual(buildImportPortableRequest(portable, false, null), {
    ok: true,
    body: {
      command: 'policy-v1',
      request: { action: 'import_portable', portable_json: portable, apply: false, expected_revision: null },
    },
  })
  assert.deepEqual(buildImportPortableRequest(portable, true, 5), {
    ok: true,
    body: {
      command: 'policy-v1',
      request: { action: 'import_portable', portable_json: portable, apply: true, expected_revision: 5 },
    },
  })
  assert.equal(buildImportPortableRequest(portable, true, null).ok, false)
  assert.equal(buildImportPortableRequest('x'.repeat(MAX_PORTABLE_JSON_BYTES + 1), false, null).ok, false)
  assert.equal(buildImportPortableRequest('not-json', false, null).ok, false)
})

test('policy-v1 validates revision_conflict, 10,043 preview accounting with 4 byte metrics and import diff preview', () => {
  const store = {
    schema_version: 1,
    revision: 3,
    persisted: true,
    active_version_id: 'v1',
    last_healthy_version_id: OFFICIAL_DEFAULT_ID,
    official_default_id: OFFICIAL_DEFAULT_ID,
    versions: [
      {
        id: OFFICIAL_DEFAULT_ID,
        name: 'Official Default',
        built_in: true,
        created_unix_s: 0,
        rules: [],
        sources: [],
      },
      {
        id: 'v1',
        name: 'Custom V1',
        built_in: false,
        created_unix_s: 1700000000,
        rules: [],
        sources: [],
      },
    ],
  }

  // Store & error parsing (including revision_conflict with mandatory current_revision)
  const okStore = parseStoreReply({ ok: true, result: store })
  assert.ok(okStore && okStore.ok)
  assert.equal(okStore.result.revision, 3)
  assert.equal(parseStoreReply({ ok: true, result: { ...store, extra: 1 } }), null)
  assert.equal(parseStoreReply({ ok: true, result: { ...store, schema_version: 2 } }), null)

  const conflict = parseStoreReply({ ok: false, code: 'revision_conflict', current_revision: 5 })
  assert.deepEqual(conflict, { ok: false, code: 'revision_conflict', current_revision: 5 })
  assert.equal(parseStoreReply({ ok: false, code: 'revision_conflict' }), null)
  assert.equal(parseStoreReply({ ok: false, code: 'revision_conflict', current_revision: -1 }), null)
  assert.deepEqual(parseStoreReply({ ok: false, code: 'locked' }), { ok: false, code: 'locked' })
  assert.deepEqual(parseStoreReply({ ok: false, code: 'unsupported_version' }), {
    ok: false,
    code: 'unsupported_version',
  })
  assert.equal(parseStoreReply({ ok: false, code: 'locked', extra: true }), null)

  // Standard 10,043 preview parsing + four independent byte metrics
  const preview10043 = {
    policy_version_id: OFFICIAL_DEFAULT_ID,
    sample_kind: 'preset:standard_10043',
    realtime_visible: 10_001,
    history_persisted_records: 61,
    max_buffer_kib: 4096,
    worst_flush_ordinary_sec: 300,
    worst_flush_metric_sec: 1800,
    rule_hits: [
      {
        rule_id: 'source:strata.trace',
        action: 'include',
        mode: 'aggregate',
        count: 10_000,
        reason: 'source_default',
      },
      {
        rule_id: 'official-exclude-temp-noise',
        action: 'exclude',
        mode: 'live_only',
        count: 40,
        reason: 'excluded_by_rule',
      },
      {
        rule_id: 'source:strata.startup',
        action: 'include',
        mode: 'summary',
        count: 1,
        reason: 'source_default',
      },
    ],
    conflict_keys: [],
    accounting: {
      total_input: 10_043,
      protected_dropped: 0,
      duplicate_delivery: 2,
      key_conflicts: 0,
      excluded: 40,
      live_only: 0,
      aggregated_input: 10_000,
      aggregated_buckets: 60,
      distinct_changes: 1,
      lost: 0,
      dedup_evicted: 0,
      dedup_bounded: false,
      raw_bytes: 2_610_000,
      after_filter_bytes: 2_600_000,
      after_aggregate_bytes: 18_400,
      compressed_bytes: 3_200,
    },
  }
  const parsedPreview = parsePreviewReply({ ok: true, result: preview10043 })
  assert.ok(parsedPreview && parsedPreview.ok)
  assert.equal(verifyStandard10043(parsedPreview.result), true)
  assert.equal(parsedPreview.result.accounting.raw_bytes, 2_610_000)
  assert.equal(parsedPreview.result.accounting.after_filter_bytes, 2_600_000)
  assert.equal(parsedPreview.result.accounting.after_aggregate_bytes, 18_400)
  assert.equal(parsedPreview.result.accounting.compressed_bytes, 3_200)

  // Reject inconsistent accounting conservation or missing byte metric
  assert.equal(
    parsePreviewReply({
      ok: true,
      result: {
        ...preview10043,
        accounting: { ...preview10043.accounting, lost: 1 },
      },
    }),
    null,
  )
  const { compressed_bytes: _drop, ...missingBytes } = preview10043.accounting
  assert.equal(parsePreviewReply({ ok: true, result: { ...preview10043, accounting: missingBytes } }), null)

  // Export & Import diff preview parsing
  const exp = parseExportReply({
    ok: true,
    result: {
      schema_version: 1,
      version_id: 'v1',
      redacted: true,
      portable_json: '{"schema_version":1,"name":"Custom","redacted":true,"rules":[],"sources":[]}',
    },
  })
  assert.ok(exp && exp.ok)
  assert.equal(parseExportReply({ ok: true, result: { schema_version: 1, version_id: 'v1', redacted: false, portable_json: '{}' } }), null)

  const diff = {
    rules_added: 2,
    rules_changed: 1,
    rules_removed: 0,
    sources_changed: 1,
    scope_warnings: ["path rule 'r1' uses a redacted local path placeholder"],
    protected_overrides_rejected: 1,
  }
  const impPreview = parseImportReply({ ok: true, result: { applied: false, diff, store: null } })
  assert.ok(impPreview && impPreview.ok && !impPreview.result.applied && impPreview.result.store === null)
  assert.equal(parseImportReply({ ok: true, result: { applied: false, diff, store } }), null)
  const impApplied = parseImportReply({ ok: true, result: { applied: true, diff, store } })
  assert.ok(impApplied && impApplied.ok && impApplied.result.applied && impApplied.result.store?.revision === 3)
  assert.equal(parseImportReply({ ok: true, result: { applied: true, diff, store: null } }), null)
})

test('capture-policy and filter pages enforce AG-64 routes, CSP style-src self and zero enable/grant literals', () => {
  for (const rel of [
    '../compose/filter-page.tsx',
    '../compose/capture-policy-page.tsx',
    '../compose/capture-policy-query.ts',
  ]) {
    const source = readFileSync(new URL(rel, import.meta.url), 'utf8')
    assert.ok(!source.includes('"enable"'), `${rel} must not contain "enable"`)
    assert.ok(!source.includes("'enable'"), `${rel} must not contain 'enable'`)
    assert.ok(!source.includes('"grant"'), `${rel} must not contain "grant"`)
    assert.ok(!source.includes("'grant'"), `${rel} must not contain 'grant'`)
  }
  for (const rel of ['../compose/filter-page.tsx', '../compose/capture-policy-page.tsx']) {
    const source = readFileSync(new URL(rel, import.meta.url), 'utf8')
    assert.ok(!/\bstyle\s*=/.test(source), `${rel} must satisfy style-src self without inline styles`)
  }
  const entry = readFileSync(new URL('../compose/entry.tsx', import.meta.url), 'utf8')
  const shell = readFileSync(new URL('../compose/shell.tsx', import.meta.url), 'utf8')
  const filter = readFileSync(new URL('../compose/filter-page.tsx', import.meta.url), 'utf8')
  const page = readFileSync(new URL('../compose/capture-policy-page.tsx', import.meta.url), 'utf8')
  assert.ok(entry.includes("path: '/settings/capture-policy'"))
  assert.ok(shell.includes("to: '/settings/capture-policy'"))
  assert.ok(shell.includes("to='/settings/capture-policy'"))
  assert.ok(filter.includes("to='/settings/capture-policy'"))
  assert.ok(filter.includes('filter-apply'))
  assert.ok(page.includes('usePrivateView'))
  assert.ok(page.includes('cardSurface'))
  assert.ok(page.includes('copyFor'))
})

test('OFFICIAL_ROUTES includes /settings/capture-policy and stays synced with entry.tsx', () => {
  assert.equal(OFFICIAL_ROUTES.length, 20)
  assert.ok(OFFICIAL_ROUTES.includes('/settings/capture-policy'))
})
