// Disposable, no-token CI host. Limit test control to the loopback WebView2 of this test process.
// AG-65 PLATFORM_ISOLATION.md reviewed at df9ca8a5b0381ebdb63a91a7a143351f186ef5df.
import { spawn, execFileSync } from 'node:child_process'
import { setTimeout as wait } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { createInterface } from 'node:readline'
import { once } from 'node:events'
import fs from 'node:fs'
import path from 'node:path'

const linux = process.platform === 'linux'
const part = process.env.TEST_PROVIDER
assert(['services', 'startup', 'security'].includes(part), 'unexpected TEST_PROVIDER: ' + part)
if (linux) assert(!fs.existsSync(process.env.RUNNER_TEMP + '/scratch'))
const secret = crypto.randomUUID()
execFileSync('cargo', ['test', '--locked', '-p', 'winstrata-core', '--test', 'history_seed', '--', '--ignored', '--exact', 'setup_saved_history'], {
  stdio: 'inherit',
  env: { ...process.env, HISTORY_SECRET: secret },
})
const app = spawn(linux ? 'target/debug/winstrata-desktop' : 'target/debug/winstrata-desktop.exe', [], {
  env: {
    ...process.env,
    XDG_STATE_HOME: process.env.RUNNER_TEMP + '/scratch',
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=19761 --remote-debugging-address=127.0.0.1',
  },
})
createInterface({input:app.stderr}).on('line',line=>{if(/^WS_(SCAN|PAIR) [a-z]+ [0-9]+ [0-9]+$/.test(line))console.log(line)})
let socket, browser
try {
  if (linux) {
    const [address] = await once(createInterface({ input: app.stdout }), 'line')
    const u = new URL(address)
    assert(u.hostname === '127.0.0.1' && u.protocol === 'http:' && u.searchParams.has('token'))
    browser = spawn('google-chrome', [
      '--headless',
      '--remote-debugging-port=19761',
      '--remote-debugging-address=127.0.0.1',
      '--user-data-dir=' + process.env.RUNNER_TEMP + '/profile',
      '--disable-background-networking',
      '--no-first-run',
      address,
    ], { stdio: 'ignore' })
  }
  let page
  for (let i = 0; i < 60 && !page; i++) {
    await wait(500)
    assert.equal(app.exitCode, null, 'desktop stopped')
    const pages = await fetch('http://127.0.0.1:19761/json/list').then(r => r.json()).catch(() => [])
    page = pages.find(p => p.type === 'page' && p.url.startsWith('http://127.0.0.1:'))
  }
  assert(page && new URL(page.webSocketDebuggerUrl).hostname === '127.0.0.1', 'WebView2 test page missing')
  socket = new WebSocket(page.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.onopen = resolve
    socket.onerror = () => reject(new Error('test transport failed'))
  })
  let id = 0
  const pending = new Map()
  const errors = []
  const commands = []
  socket.onmessage = e => {
    const response = JSON.parse(e.data)
    if (
      response.method === 'Runtime.exceptionThrown' ||
      (response.method === 'Runtime.consoleAPICalled' && ['error', 'warning'].includes(response.params.type))
    ) {
      errors.push([response.method, response.params.type])
    }
    if (response.method === 'Network.requestWillBeSent') {
      const req = response.params?.request
      if (req?.method === 'POST' && typeof req.url === 'string' && req.url.endsWith('/command') && typeof req.postData === 'string') {
        commands.push(req.postData)
      }
    }
    if (response.id && pending.has(response.id)) {
      const entry = pending.get(response.id)
      pending.delete(response.id)
      clearTimeout(entry.timer)
      if (response.error || response.result?.exceptionDetails) entry.reject(new Error('test command failed ' + entry.method))
      else entry.resolve(response.result)
    }
  }
  const call = (method, params = {}) => new Promise((resolve, reject) => {
    const reqId = ++id
    const timer = setTimeout(() => {
      pending.delete(reqId)
      reject(new Error('timeout ' + method))
    }, 12000)
    pending.set(reqId, { resolve, reject, timer, method })
    socket.send(JSON.stringify({ id: reqId, method, params }))
  })
  const evaluate = async expression => (await call('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result.value
  await call('Runtime.enable', {})
  await call('Network.enable', {})

  const until = async (expr, label) => {
    for (let i = 0; i < 48; i++) {
      if (await evaluate(expr)) return
      await wait(150)
    }
    console.log('Page state', await evaluate('({head:[...document.querySelectorAll("h1")].map(e=>e.innerText),path:location.pathname,status:[...document.querySelectorAll("main [role=status]")].map(e=>e.innerText.slice(0,160))})'))
    console.log('Visible actions', await evaluate('Array.from(document.querySelectorAll("main button,main a")).filter(e=>e.getBoundingClientRect().width>0).map(e=>e.innerText.slice(0,60)).slice(0,40)'))
    console.log('Alerts', await evaluate('Array.from(document.querySelectorAll("main [role=alert]")).map(e=>[e.dataset.slot,e.classList.contains("text-destructive"),e.innerText.slice(0,140)])'))
    console.log('Monitor status', await evaluate('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.enabled||s.onboarding.optedIn.includes(p.id)).map(p=>[p.id,p.phase,p.enabled,!!p.pid]))'))
    throw new Error('missing ' + label)
  }
  async function click(selector) {
    const el = 'document.querySelector(' + JSON.stringify(selector) + ')'
    await until('!!' + el, selector)
    await evaluate(el + '.click()')
    await wait(350)
  }
  await until('!!document.querySelector(\'a[href="/settings"]\')', 'Settings')
  assert.equal(await evaluate("location.hostname==='127.0.0.1' && document.title==='WinStrata' && !document.querySelector('vite-error-overlay')"), true)
  console.log(linux ? 'Chrome' : 'WebView2', await evaluate('navigator.userAgent'), await evaluate('[innerWidth,innerHeight]'), 'provider=' + part)

  async function command(commandName, opts = {}) {
    const body = JSON.stringify(JSON.stringify({ command: commandName, ...opts }))
    const r = await evaluate('(async()=>{const r=await fetch("/command",{method:"POST",headers:{"Content-Type":"application/json"},body:' + body + '}); return [r.status,await r.json()]})()')
    assert.equal(r?.[0], 200, commandName + ' ' + JSON.stringify(r?.[1]?.error))
    return r[1]
  }
  const has = text => 'document.querySelector("main").innerText.includes(' + JSON.stringify(text) + ')'
  const input = async (selector, value) => {
    const q = 'document.querySelector(' + JSON.stringify(selector) + ')'
    await until('!!' + q + ' && !' + q + '.disabled', selector)
    await evaluate('(()=>{const el=' + q + ';el.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(el,' + JSON.stringify(value) + ');el.dispatchEvent(new Event("input",{bubbles:true}));})()')
    await wait(110)
  }
  const press = async name => {
    const button = 'Array.from(document.querySelectorAll("main button")).find(b=>b.innerText.trim()===' + JSON.stringify(name) + ' && !b.disabled)'
    await until('!!(' + button + ')', name)
    await evaluate('(()=>{const e=' + button + ';e.scrollIntoView({block:"center"});e.click()})()')
    await wait(200)
  }
  const resize = async (width, height = 818) => {
    await call('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })
    await wait(170)
  }
  await resize(1340)
  const state = async () => await evaluate('fetch("/state").then(r=>r.json())')

  const ids = ['strata.services', 'strata.startup', 'strata.security']
  const report = (s, pluginId) => s.plugins.find(p => p.id === pluginId)
  const pids = s => ids.map(pluginId => report(s, pluginId).pid)
  const choose = async pluginId => {
    const name = report(await state(), pluginId).name
    const tile = 'Array.from(document.querySelectorAll(".ws-plugin-tile")).find(e=>e.innerText.includes(' + JSON.stringify(name) + '))'
    await until('!!(' + tile + ')', pluginId + ' in market')
    await evaluate('(()=>{const tile=(' + tile + ');tile.scrollIntoView({block:"center"});tile.click()})()')
    const box = 'main [role="checkbox"][aria-label="' + name + '"]'
    await until('!!document.querySelector(' + JSON.stringify(box) + ')', pluginId + ' checkbox')
    await until('document.activeElement?.id==="plugin-details" && document.activeElement.getBoundingClientRect().top<innerHeight && document.activeElement.getBoundingClientRect().bottom>0', 'selected detail focus')
    return box
  }
  const select = async (pluginId, on = true) => {
    const box = await choose(pluginId)
    const q = 'document.querySelector(' + JSON.stringify(box) + ')'
    await until('!' + q + '.disabled', pluginId + ' permission')
    assert.equal(await evaluate(q + '.dataset.state'), on ? 'unchecked' : 'checked')
    await click(box)
    await until(q + '.dataset.state==="' + (on ? 'checked' : 'unchecked') + '"', pluginId + ' selected')
    const s = await state()
    assert.equal(s.onboarding.optedIn.includes(pluginId), on)
    assert.equal(report(s, pluginId).enabled, on)
  }

  const goSecurity = async () => {
    await click('a[href="/activity"]')
    await click('main a[href="/activity/security"]')
    const expected = 'security' === 'security' ? ['Security status', '安全状况'] : ['Program dependencies', '程序依赖']
    await until(JSON.stringify(expected) + '.includes(document.querySelector("h1")?.innerText.trim())', '/activity/' + 'security')
  }

  const cardExpr = 'Array.from(document.querySelectorAll("main [data-kind]")).find(c=>/Shared services & startup check|共享服务与启动项核对/.test(c.innerText))'
  const cardTextExpr = '((' + cardExpr + ')?.innerText || "")'
  const cardHas = text => cardTextExpr + '.includes(' + JSON.stringify(text) + ')'
  const svcSeqExpr = '(' + cardTextExpr + '.match(/(?:Services|服务样本) #([0-9]+) · /)?.[1] || "")'
  const stSeqExpr = '(' + cardTextExpr + '.match(/(?:Startup|启动项样本) #([0-9]+) · /)?.[1] || "")'
  const cardPress = async label => {
    const btn = 'Array.from((' + cardExpr + ')?.querySelectorAll("button") || []).find(b=>b.innerText.trim()===' + JSON.stringify(label) + ' && !b.disabled)'
    await until('!!(' + btn + ')', label)
    await evaluate('(()=>{const e=' + btn + ';e.scrollIntoView({block:"center"});e.click()})()')
    await wait(250)
  }
  const empty = async () => {
    assert(!await evaluate(svcSeqExpr), 'services sequence should be cleared')
    assert(!await evaluate(stSeqExpr), 'startup sequence should be cleared')
    assert(!await evaluate('!!((' + cardExpr + ')?.querySelector("table"))'), 'persistence table should be cleared')
  }
  const openCheck = async () => {
    const mark = commands.length
    await goSecurity()
    await wait(800)
    assert.equal(commands.slice(mark).filter(b => b.includes('"shared-persistence"')).length, 0)
    await empty()
    await cardPress('Check services & startup')
    await until('Number(' + svcSeqExpr + ')>0 && Number(' + stSeqExpr + ')>0', 'persistence results')
    assert(await evaluate(cardHas('Checked')), 'checked timestamp label missing')
    return [Number(await evaluate(svcSeqExpr)), Number(await evaluate(stSeqExpr))]
  }
  const unlock = async () => {
    await click('a[href="/settings"]')
    await input('main input[type="password"]', secret)
    await press('Unlock Vault')
    await until(has('Lock Vault'), 'unlock confirmed')
  }

  const userDir = path.join(process.env.RUNNER_TEMP, 'saved-history', (await state()).user)
  const assertZeroPersistenceWrites = () => {
    for (const [plugin, files] of [
      ['strata.services', ['state.json', 'events.jsonl', 'samples', 'released']],
      ['strata.startup', ['inventory.json', 'state.json', 'events.jsonl', 'samples', 'released']],
    ]) {
      for (const file of files) {
        assert(!fs.existsSync(path.join(userDir, 'plugins', 'state', plugin, file)), plugin + ' wrote ' + file)
      }
    }
  }

  // Turn dashboard auto-refresh OFF (refreshMs: 0) before exercising auto-lock & recovery.
  await command('set-dashboard', {
    layout: {
      widgets: ['workspace', 'modes', 'plugins-summary', 'storage-guard', 'service-telemetry'],
      hidden: [],
      density: 'comfortable',
      refreshMs: 0,
    },
  })
  const initState = await state()
  assert(initState.protection.locked)
  assert.equal(initState.onboarding.scope.watchProcesses, false)
  assert.equal(initState.onboarding.scope.interfaces.length, 0)
  await unlock()
  await click('a[href="/plugins"]')
  for (const pluginId of ids) await select(pluginId)
  await click('a[href="/service"]')
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>["strata.services","strata.startup","strata.security"].every(id=>s.plugins.find(p=>p.id===id)?.phase==="running"))', 'three persistence providers live')
  const before = pids(await state())
  assert(before.every(p => p > 0) && new Set(before).size === 3)
  assert.equal((await state()).dashboard.refreshMs, 0)
  await openCheck()

  // 1. Auto-lock with dashboard refresh OFF clears visible persistence view and stops all three providers.
  // Wait on DOM alone (>= 8.2s) so /activity/security's own 1s refresh timer (not test polling) proves auto-clear.
  await wait(8200)
  await until(cardHas('Unlock the vault') + ' && !(' + svcSeqExpr + ') && !(' + stSeqExpr + ')', 'autolock cleared persistence view')
  const locked = await state()
  console.log('AUTOLOCK', locked.protection.locked, locked.run, locked.paused)
  assert(locked.protection.locked)
  assert.deepEqual(pids(locked), [null, null, null])
  await empty()
  assert(await evaluate(cardHas('Unlock the vault')))
  assertZeroPersistenceWrites()
  console.log('PASS autolock clears persistence view and stops all three providers while dashboard refresh is off')

  // 2. Unlock does NOT echo prior persistence rows and guides user to reconnect via Service.
  await unlock()
  await goSecurity()
  await empty()
  await until(cardHas('To reconnect enabled plugins'), 'recover view instructions after unlock')
  await evaluate('(' + cardExpr + ').querySelector(\'a[href="/service"]\').click()')
  await wait(350)
  if ((await state()).run === 'live') {
    if (!(await state()).paused) await press('Pause')
    await press('Resume')
  } else {
    await press('Live')
  }
  await until('fetch("/state").then(r=>r.json()).then(s=>["strata.services","strata.startup","strata.security"].every(id=>s.plugins.find(p=>p.id===id)?.phase==="running"))', 'reconnected after unlock')
  const now = pids(await state())
  assert(now.every((p, i) => p > 0 && p !== before[i]))
  await openCheck()
  console.log('PASS restored after unlock through Settings and Service without echoing prior data')

  // 3. Force-kill strata.services, strata.startup, or strata.security; verify clear, sibling survival & toggle recovery.
  const gone = ids.indexOf('strata.' + part)
  const healthy = [0, 1, 2].filter(i => i !== gone)
  const pid = now[gone]
  const expectedFile = path.resolve('target/debug/winstrata-strata-' + part + (linux ? '' : '.exe'))
  if (linux) {
    assert.equal(fs.realpathSync('/proc/' + pid + '/exe'), fs.realpathSync(expectedFile))
    process.kill(pid, 'SIGKILL')
  } else {
    const env = { ...process.env, WS_THIS_APP: expectedFile, WS_THIS_PID: String(pid) }
    execFileSync('pwsh', [
      '-NoProfile',
      '-NonInteractive',
      '-Command',
      '$ErrorActionPreference="Stop"; $app=Get-Process -Id ([int]$env:WS_THIS_PID); if($app.Path -ne $env:WS_THIS_APP) { throw "wrong fixture" }; Stop-Process -InputObject $app -ErrorAction Stop',
    ], { env, stdio: 'inherit' })
  }
  await wait(2350)
  const exited = await state()
  console.log('EXITED', ids.map(pluginId => [pluginId, report(exited, pluginId).phase, !!report(exited, pluginId).pid]))
  for (const h of healthy) {
    assert.equal(report(exited, ids[h]).pid, now[h], 'surviving provider PID must remain unchanged: ' + ids[h])
    assert.equal(report(exited, ids[h]).phase, 'running')
  }
  assert.equal(report(exited, ids[gone]).pid, null)
  assert.equal(report(exited, ids[gone]).phase, 'faulted')
  assert.equal(report(exited, ids[gone]).enabled, true)
  await empty()
  const expectedGuide = part === 'security'
    ? 'turn the stopped plugin off and back on'
    : part === 'services'
      ? 'StrataServices is stopped — restart in Plugins'
      : 'StrataStartup is stopped — restart in Plugins'
  await until(cardHas(expectedGuide), 'stopped provider guidance for ' + part)
  await evaluate('(' + cardExpr + ').querySelector(\'a[href="/plugins"]\').click()')
  await wait(350)
  await select(ids[gone], false)
  await select(ids[gone], true)
  await until('fetch("/state").then(r=>r.json()).then(s=>["strata.services","strata.startup","strata.security"].every(id=>s.plugins.find(p=>p.id===id)?.phase==="running"))', 'recovered after provider toggle')
  await openCheck()
  const recovered = pids(await state())
  assert(recovered[gone] > 0 && recovered[gone] !== pid)
  for (const h of healthy) {
    assert.equal(recovered[h], now[h], 'surviving sibling PID must stay unchanged after recovery: ' + ids[h])
  }
  console.log('PASS exited ' + part + ' cleared persistence view, surviving siblings kept PIDs across recovery')

  // 4. Route leave clears visible persistence view and sends op:"clear" (usePrivateView) + global stop.
  const leaveMark = commands.length
  await click('a[href="/settings"]')
  await wait(350)
  assert(commands.slice(leaveMark).map(r => JSON.parse(r)).some(c => c.command === 'shared-persistence' && c.op === 'clear'), 'expected op:clear on route leave')
  await goSecurity()
  await empty()
  assert(!commands.some(body => /"(?:enable|grant)"/.test(body)), 'privacy workflow must never send enable or grant commands')
  assertZeroPersistenceWrites()
  await click('a[href="/service"]')
  await press('Stop')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.run==="stopped")', 'global stop')
  console.log('Console exception or warning events', JSON.stringify(errors))
  assert.equal(errors.length, 0)
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
