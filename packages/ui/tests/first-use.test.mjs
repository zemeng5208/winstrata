import assert from 'node:assert/strict'
import test from 'node:test'
import { formatBytes, implemented, pluginChecked, pluginToggle, quickSteps, retentionDays, runningPhase, wholeNumber } from '../compose/api.ts'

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
