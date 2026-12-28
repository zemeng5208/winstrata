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
const route = process.env.TEST_ROUTE || 'security'
assert(['security', 'dependencies'].includes(route), 'unexpected TEST_ROUTE: ' + route)
if (linux) assert(!fs.existsSync(process.env.RUNNER_TEMP + '/scratch'))
const secret = crypto.randomUUID()
execFileSync('cargo', ['test', '--locked', '-p', 'winstrata-core', '--test', 'history_seed', '--', '--ignored', '--exact', 'setup_saved_history'], {
  stdio: 'inherit',
  env: { ...process.env, HISTORY_SECRET: secret },
})

let probe
let probePath = null
if (route === 'dependencies') {
  assert(process.env.PERF_PROBE && fs.existsSync(process.env.PERF_PROBE), 'PERF_PROBE missing')
  probePath = path.join(process.env.RUNNER_TEMP, 'view-scope', linux ? 'view-probe' : 'view-probe.exe')
  fs.copyFileSync(process.env.PERF_PROBE, probePath)
  if (linux) fs.chmodSync(probePath, 0o755)
  probe = spawn(probePath, [], { stdio: ['pipe', 'pipe', 'ignore'] })
  const [line] = await once(createInterface({ input: probe.stdout }), 'line')
  assert(Number(line.trim()) > 0, 'view-probe did not emit pid')
}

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
  console.log(linux ? 'Chrome' : 'WebView2', await evaluate('navigator.userAgent'), await evaluate('[innerWidth,innerHeight]'), 'route=' + route)

  async function commandRaw(commandName, opts = {}) {
    const body = JSON.stringify(JSON.stringify({ command: commandName, ...opts }))
    return await evaluate('(async()=>{const r=await fetch("/command",{method:"POST",headers:{"Content-Type":"application/json"},body:' + body + '}); return [r.status,await r.json()]})()')
  }
  async function command(commandName, opts = {}) {
    const r = await commandRaw(commandName, opts)
    assert.equal(r?.[0], 200, commandName + ' ' + JSON.stringify(r?.[1]?.error))
    return r[1]
  }
  const has = text => 'document.querySelector("main").innerText.includes(' + JSON.stringify(text) + ')'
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
  const screenshot = async name => {
    const shot = await call('Page.captureScreenshot', { format: 'jpeg', quality: 78 })
    for (const chunk of shot.data.match(/.{1,1800}/g)) console.log('HISTORYIMAGE' + name, chunk)
  }
  await resize(1340)
  const state = async () => await evaluate('fetch("/state").then(r=>r.json())')
  const report = (s, pluginId) => s.plugins.find(p => p.id === pluginId)

  const goActivityRoute = async sub => {
    await click('a[href="/activity"]')
    await click('main a[href="/activity/' + sub + '"]')
    const expected = sub === 'security' ? ['Security status', '安全状况'] : ['Program dependencies', '程序依赖']
    await until(JSON.stringify(expected) + '.includes(document.querySelector("h1")?.innerText.trim())', '/activity/' + sub)
  }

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
  const assertNoEnableGrant = () => {
    assert(!commands.some(body => /"(?:enable|grant)"/.test(body)), 'workflow must never send enable or grant commands')
  }

  const layout = async (phase, language, theme, cardFinderExpr) => {
    const reportObj = await evaluate(`(()=>{
      const main=document.querySelector("main");
      const mRect=main.getBoundingClientRect();
      const sel="section,div.glass,dl,dd,dt,button,p,pre,input,summary,table,th,td";
      const overflow=Array.from(main.querySelectorAll(sel))
        .filter(e=>!(e.matches("table,th,td") && e.closest("[data-slot=table-container]")))
        .filter(e=>e.getBoundingClientRect().width && (
          e.clientWidth+2<e.scrollWidth ||
          e.getBoundingClientRect().right>mRect.right+2 ||
          e.getBoundingClientRect().left<mRect.left-2
        ))
        .map(e=>[e.tagName,e.id,e.className,e.clientWidth,e.scrollWidth,e.innerText.slice(0,42)])
        .slice(0,6);
      const card=(${cardFinderExpr});
      const cardOverflow=card?Array.from(card.querySelectorAll("*"))
        .filter(e=>!(e.closest("[data-slot=table-container]") && !e.matches("[data-slot=table-container]")))
        .filter(e=>e.getBoundingClientRect().width && (
          e.clientWidth+2<e.scrollWidth ||
          e.getBoundingClientRect().right>mRect.right+2 ||
          e.getBoundingClientRect().left<mRect.left-2
        ))
        .map(e=>[e.tagName,e.className,e.clientWidth,e.scrollWidth,e.innerText.slice(0,42)])
        .slice(0,6):[];
      return {
        width:innerWidth,
        doc:document.documentElement.scrollWidth,
        area:main.clientWidth,
        content:main.scrollWidth,
        overflow:overflow.concat(cardOverflow),
        theme:document.documentElement.dataset.theme,
        language:document.documentElement.lang
      };
    })()`)
    assert.equal(reportObj.theme, theme)
    assert.equal(reportObj.language, language)
    assert(reportObj.width >= reportObj.doc && reportObj.content <= reportObj.area + 2 && !reportObj.overflow.length, phase + ' ' + JSON.stringify(reportObj))
  }

  const PERSISTENCE_FLAGS = new Set([
    'auto_start',
    'non_system_path',
    'unquoted_spaces',
    'config_unavailable',
    'exit_nonzero',
    'binary_absent',
    'disabled',
    'partial_read',
    'machine_scope',
  ])

  const validatePersistencePage = (data, ids, expected = {}, previous = null) => {
    const keys = [
      'sample', 'servicesPid', 'startupPid', 'securityPid',
      'servicesSequence', 'servicesSampledNs', 'servicesCoverage',
      'startupSequence', 'startupSampledNs', 'startupCoverage',
      'checkedNs', 'partial', 'counts', 'kind', 'flaggedOnly',
      'total', 'matched', 'offset', 'nextOffset', 'rows',
    ]
    assert.deepEqual(Object.keys(data).sort(), [...keys].sort(), 'unexpected PersistencePage keys')
    assert.equal(data.securityPid, ids.securityPid)
    assert.equal(data.servicesPid, ids.servicesPid)
    assert.equal(data.startupPid, ids.startupPid)
    assert(typeof data.sample === 'string' && data.sample.length > 0 && data.sample.length <= 80)
    assert(/^[1-9]\d*$/.test(data.checkedNs))
    assert.equal(typeof data.partial, 'boolean')
    if (ids.servicesPid === null) {
      assert.equal(data.servicesSequence, null)
      assert.equal(data.servicesSampledNs, null)
      assert.equal(data.servicesCoverage, null)
    } else {
      assert(/^[1-9]\d*$/.test(data.servicesSequence))
      assert(/^[1-9]\d*$/.test(data.servicesSampledNs))
      assert(['complete', 'active_only', 'partial'].includes(data.servicesCoverage))
    }
    if (ids.startupPid === null) {
      assert.equal(data.startupSequence, null)
      assert.equal(data.startupSampledNs, null)
      assert.equal(data.startupCoverage, null)
    } else {
      assert(/^[1-9]\d*$/.test(data.startupSequence))
      assert(/^[1-9]\d*$/.test(data.startupSampledNs))
      assert(['windows', 'host_files', 'partial'].includes(data.startupCoverage))
    }
    assert.deepEqual(Object.keys(data.counts).sort(), ['drivers', 'flagged', 'services', 'startup', 'tasks'])
    const c = data.counts
    assert.equal(c.services + c.drivers + c.startup + c.tasks, data.total)
    assert(c.flagged <= data.total)
    if (expected.kind !== undefined) assert.equal(data.kind, expected.kind)
    if (expected.flaggedOnly !== undefined) assert.equal(data.flaggedOnly, expected.flaggedOnly)
    if (expected.offset !== undefined) assert.equal(data.offset, expected.offset)
    assert(Array.isArray(data.rows) && data.rows.length <= 24)
    const expectedLen = data.matched === 0 ? 0 : Math.min(24, data.matched - data.offset)
    assert.equal(data.rows.length, expectedLen)
    const expectedNext = data.offset + data.rows.length < data.matched ? data.offset + data.rows.length : null
    assert.equal(data.nextOffset, expectedNext)
    const seen = new Set()
    for (const row of data.rows) {
      assert.deepEqual(Object.keys(row).sort(), ['detail', 'flags', 'id', 'kind', 'name', 'origin', 'path', 'principal', 'scope', 'state'])
      if (data.kind !== 'all') assert.equal(row.kind, data.kind)
      assert(Array.isArray(row.flags))
      for (const f of row.flags) assert(PERSISTENCE_FLAGS.has(f), 'unexpected flag: ' + f)
      if (data.flaggedOnly) assert(row.flags.length > 0)
      const k = row.kind + ':' + row.id
      assert(!seen.has(k), 'duplicate row key: ' + k)
      seen.add(k)
    }
    if (previous) {
      assert.equal(data.sample, previous.sample)
      assert.equal(data.servicesSequence, previous.servicesSequence)
      assert.equal(data.servicesSampledNs, previous.servicesSampledNs)
      assert.equal(data.startupSequence, previous.startupSequence)
      assert.equal(data.startupSampledNs, previous.startupSampledNs)
      assert.equal(data.checkedNs, previous.checkedNs)
      assert.deepEqual(data.counts, previous.counts)
    }
  }

  if (route === 'security') {
    const ids = ['strata.security', 'strata.services', 'strata.startup']
    const pids = s => ids.map(pluginId => report(s, pluginId).pid)
    const cardExpr = 'Array.from(document.querySelectorAll("main [data-kind]")).find(c=>/Shared services & startup check|共享服务与启动项核对/.test(c.innerText))'
    const cardTextExpr = '((' + cardExpr + ')?.innerText || "")'
    const svcSeqExpr = '(' + cardTextExpr + '.match(/(?:Services|服务样本) #([0-9]+) · /)?.[1] || "")'
    const stSeqExpr = '(' + cardTextExpr + '.match(/(?:Startup|启动项样本) #([0-9]+) · /)?.[1] || "")'
    const cardHas = text => cardTextExpr + '.includes(' + JSON.stringify(text) + ')'
    const cardPress = async matcher => {
      const btn = 'Array.from((' + cardExpr + ')?.querySelectorAll("button") || []).find(b=>' + matcher + ' && !b.disabled)'
      await until('!!(' + btn + ')', 'card button ' + matcher)
      await evaluate('(()=>{const e=' + btn + ';e.scrollIntoView({block:"center"});e.click()})()')
      await wait(250)
    }
    const cardCheckbox = async labelRe => {
      const box = 'Array.from((' + cardExpr + ')?.querySelectorAll("label") || []).find(l=>' + labelRe + '.test(l.innerText))?.querySelector(\'[role="checkbox"]\')'
      await until('!!(' + box + ') && !(' + box + ').disabled', 'checkbox ' + labelRe)
      await evaluate('(()=>{const e=' + box + ';e.scrollIntoView({block:"center"});e.click()})()')
      await wait(250)
    }
    const persistenceEmpty = async () => {
      assert(!await evaluate(svcSeqExpr), 'services sequence should be cleared')
      assert(!await evaluate(stSeqExpr), 'startup sequence should be cleared')
      assert(!await evaluate('!!((' + cardExpr + ')?.querySelector("table"))'), 'persistence table should be cleared')
    }

    // 1. Preconditions on /activity/security + verify /plugins direct links for Services & Startup
    const preMark = commands.length
    await goActivityRoute('security')
    await wait(900)
    assert.equal(commands.slice(preMark).filter(b => b.includes('"shared-persistence"')).length, 0)
    await until(cardHas('Turn on StrataSecurity in Plugins.'), 'security precondition')
    await persistenceEmpty()
    await click('a[href="/plugins"]')
    for (const pluginId of ids) {
      await select(pluginId)
      if (pluginId === 'strata.services' || pluginId === 'strata.startup') {
        assert(await evaluate('!!document.querySelector(\'main a[href="/activity/security"]\')'), pluginId + ' missing /activity/security link')
        assert(await evaluate('!!document.querySelector(\'main a[href="/activity/dependencies"]\')'), pluginId + ' missing /activity/dependencies link')
      }
    }
    const midMark = commands.length
    await goActivityRoute('security')
    await wait(800)
    assert.equal(commands.slice(midMark).filter(b => b.includes('"shared-persistence"')).length, 0)
    await until(cardHas('Start or resume live monitoring.'), 'live guidance')
    await click('a[href="/service"]')
    await press('Live')
    await until('fetch("/state").then(r=>r.json()).then(s=>["strata.security","strata.services","strata.startup"].every(id=>s.plugins.find(p=>p.id===id)?.phase==="running"))', 'three persistence providers live')
    const before = pids(await state())
    assert(before.every(p => p > 0) && new Set(before).size === 3)
    assert.equal((await state()).onboarding.scope.watchProcesses, false)

    // 2. Direct API contract + 403/400 matrix + 24-row zero-resample pagination + clear
    const [secPid, svcPid, stPid] = before
    for (const bad of [
      { op: 'open', securityPid: secPid, servicesPid: null, startupPid: null, kind: 'all' },
      { op: 'open', securityPid: 0, servicesPid: svcPid, startupPid: stPid, kind: 'all' },
      { op: 'open', securityPid: secPid, servicesPid: secPid, startupPid: stPid, kind: 'all' },
      { op: 'open', securityPid: secPid, servicesPid: svcPid, startupPid: svcPid, kind: 'all' },
      { op: 'open', securityPid: secPid, servicesPid: svcPid, startupPid: stPid, kind: 'all', reader: 1 },
      { op: 'open', securityPid: secPid, servicesPid: svcPid, startupPid: stPid, kind: 'all', flaggedOnly: true },
      { op: 'open', securityPid: secPid, servicesPid: svcPid, startupPid: stPid, kind: 'unknown' },
      { op: 'open', securityPid: secPid, servicesPid: svcPid, startupPid: stPid, kind: 'all', extra: 1 },
    ]) {
      const rejected = await commandRaw('shared-persistence', bad)
      assert.equal(rejected?.[0], 403, 'expected 403 for ' + JSON.stringify(bad))
    }
    for (const mismatch of [
      { op: 'open', securityPid: secPid, servicesPid: null, startupPid: stPid, kind: 'service' },
      { op: 'open', securityPid: secPid, servicesPid: svcPid, startupPid: null, kind: 'task' },
    ]) {
      const rejected = await commandRaw('shared-persistence', mismatch)
      assert.equal(rejected?.[0], 400, 'expected 400 for ' + JSON.stringify(mismatch))
      assert.equal(rejected?.[1]?.error, 'invalid_input')
    }
    const idObj = { securityPid: secPid, servicesPid: svcPid, startupPid: stPid }
    const opened = await command('shared-persistence', { op: 'open', ...idObj, kind: 'all' })
    validatePersistencePage(opened, idObj, { kind: 'all', flaggedOnly: false, offset: 0 })
    const svcPage = await command('shared-persistence', {
      op: 'page', ...idObj, sample: opened.sample, kind: 'service', flaggedOnly: false, offset: 0,
    })
    validatePersistencePage(svcPage, idObj, { kind: 'service', flaggedOnly: false, offset: 0 }, opened)
    const flaggedPage = await command('shared-persistence', {
      op: 'page', ...idObj, sample: opened.sample, kind: 'all', flaggedOnly: true, offset: 0,
    })
    validatePersistencePage(flaggedPage, idObj, { kind: 'all', flaggedOnly: true, offset: 0 }, opened)
    if (opened.nextOffset !== null) {
      const page2 = await command('shared-persistence', {
        op: 'page', ...idObj, sample: opened.sample, kind: 'all', flaggedOnly: false, offset: opened.nextOffset,
      })
      validatePersistencePage(page2, idObj, { kind: 'all', flaggedOnly: false, offset: opened.nextOffset }, opened)
    } else if (!linux) {
      throw new Error('Windows host expected >24 persistence rows for server pagination, got ' + opened.matched)
    }
    assert.equal((await command('shared-persistence', { op: 'clear', ...idObj, sample: opened.sample })).ok, true)
    assert.equal((await command('shared-persistence', { op: 'clear', ...idObj, sample: opened.sample })).ok, true)
    const afterClear = await commandRaw('shared-persistence', {
      op: 'page', ...idObj, sample: opened.sample, kind: 'all', flaggedOnly: false, offset: 0,
    })
    assert.equal(afterClear?.[0], 400)
    assert.equal(afterClear?.[1]?.error, 'missing')
    assertZeroPersistenceWrites()
    console.log('PASS PERSISTENCE contract', opened.servicesSequence, opened.startupSequence, opened.total, opened.counts.flagged)

    // 3. Bilingual (en, zh-CN) x 3 themes x 14 widths x both sidebars + UI open/filter/flagged/page/clear
    let n = 0
    for (const language of ['en', 'zh-CN']) {
      await command('set-language', { language })
      for (const theme of ['black-acrylic', 'white-acrylic', 'liquid-glass']) {
        const zh = language !== 'en'
        await command('set-theme', { theme })
        await call('Page.reload', {})
        await wait(780)
        await until('!!document.querySelector(\'a[href="/settings"]\')', 'shell after reload')
        await resize(1340)
        const mountMark = commands.length
        await goActivityRoute('security')
        await wait(850)
        assert.equal(commands.slice(mountMark).filter(b => b.includes('"shared-persistence"')).length, 0)
        await persistenceEmpty()

        // Open (strict 6-key request, flaggedOnly=false)
        const openMark = commands.length
        await cardPress('b.innerText.trim()===' + JSON.stringify(zh ? '核对服务与启动项' : 'Check services & startup'))
        await until('Number(' + svcSeqExpr + ')>0 && Number(' + stSeqExpr + ')>0', 'persistence sample loaded')
        const openCmds = commands.slice(openMark).map(r => JSON.parse(r)).filter(c => c.command === 'shared-persistence' && c.op === 'open')
        assert(openCmds.length >= 1)
        const lastOpen = openCmds[openCmds.length - 1]
        assert.deepEqual(Object.keys(lastOpen).sort(), ['command', 'kind', 'op', 'securityPid', 'servicesPid', 'startupPid'])
        assert.equal(lastOpen.securityPid, secPid)
        assert.equal(lastOpen.servicesPid, svcPid)
        assert.equal(lastOpen.startupPid, stPid)
        assert.equal(lastOpen.kind, 'all')
        const svcSeq1 = await evaluate(svcSeqExpr)
        const stSeq1 = await evaluate(stSeqExpr)

        // Category switch: Services -> All (must emit op:"page" with zero resample!)
        const filterMark = commands.length
        await cardPress('b.innerText.trim().startsWith(' + JSON.stringify(zh ? '服务 (' : 'Services (') + ')')
        await until('Array.from((' + cardExpr + ')?.querySelectorAll("button")||[]).some(b=>b.innerText.trim().startsWith(' + JSON.stringify(zh ? '服务 (' : 'Services (') + ') && b.getAttribute("aria-pressed")==="true")', 'services filter active')
        const filterCmds = commands.slice(filterMark).map(r => JSON.parse(r)).filter(c => c.command === 'shared-persistence' && c.op === 'page')
        assert(filterCmds.length >= 1)
        assert.deepEqual(Object.keys(filterCmds[filterCmds.length - 1]).sort(), ['command', 'flaggedOnly', 'kind', 'offset', 'op', 'sample', 'securityPid', 'servicesPid', 'startupPid'])
        assert.equal(filterCmds[filterCmds.length - 1].kind, 'service')
        assert.equal(filterCmds[filterCmds.length - 1].flaggedOnly, false)
        assert.equal(filterCmds[filterCmds.length - 1].offset, 0)
        assert.equal(await evaluate(svcSeqExpr), svcSeq1, 'category switch must not resample Services')
        assert.equal(await evaluate(stSeqExpr), stSeq1, 'category switch must not resample Startup')

        await cardPress('b.innerText.trim().startsWith(' + JSON.stringify(zh ? '全部 (' : 'All (') + ')')
        await until('Array.from((' + cardExpr + ')?.querySelectorAll("button")||[]).some(b=>b.innerText.trim().startsWith(' + JSON.stringify(zh ? '全部 (' : 'All (') + ') && b.getAttribute("aria-pressed")==="true")', 'all filter active')
        assert.equal(await evaluate(svcSeqExpr), svcSeq1)
        assert.equal(await evaluate(stSeqExpr), stSeq1)

        // Flagged items only toggle ON then OFF (zero resample)
        const flagBoxExpr = 'Array.from((' + cardExpr + ')?.querySelectorAll("label") || []).find(l=>' + (zh ? '/仅看需关注项/' : '/Flagged items only/') + '.test(l.innerText))?.querySelector(\'[role="checkbox"]\')'
        const flagMark = commands.length
        await cardCheckbox(zh ? '/仅看需关注项/' : '/Flagged items only/')
        await until('(' + flagBoxExpr + ')?.dataset.state==="checked"', 'flaggedOnly checked')
        const flagCmds = commands.slice(flagMark).map(r => JSON.parse(r)).filter(c => c.command === 'shared-persistence' && c.op === 'page')
        assert(flagCmds.some(c => c.flaggedOnly === true && c.offset === 0), 'expected flaggedOnly=true page request')
        assert.equal(await evaluate(svcSeqExpr), svcSeq1, 'flaggedOnly must not resample Services')
        assert.equal(await evaluate(stSeqExpr), stSeq1, 'flaggedOnly must not resample Startup')
        await cardCheckbox(zh ? '/仅看需关注项/' : '/Flagged items only/')
        await until('(' + flagBoxExpr + ')?.dataset.state==="unchecked"', 'flaggedOnly unchecked')
        assert.equal(await evaluate(svcSeqExpr), svcSeq1)

        // 24-row server pagination Next -> Previous (mandatory on Windows, exercised on Linux whenever >24 rows)
        const nextBtnEnabled = await evaluate('!!Array.from((' + cardExpr + ')?.querySelectorAll("button")||[]).find(b=>b.innerText.trim()===' + JSON.stringify(zh ? '下一页' : 'Next') + ' && !b.disabled)')
        if (!linux) assert(nextBtnEnabled, 'Windows should have >24 persistence rows for Next page')
        if (nextBtnEnabled) {
          const pageMark = commands.length
          await cardPress('b.innerText.trim()===' + JSON.stringify(zh ? '下一页' : 'Next'))
          await until(cardHas('25–'), 'second page range 25–')
          const pageCmds = commands.slice(pageMark).map(r => JSON.parse(r)).filter(c => c.command === 'shared-persistence' && c.op === 'page')
          assert(pageCmds.some(c => c.offset === 24), 'expected offset=24 page request')
          assert.equal(await evaluate(svcSeqExpr), svcSeq1, 'Next page must not resample Services')
          assert.equal(await evaluate(stSeqExpr), stSeq1, 'Next page must not resample Startup')
          await cardPress('b.innerText.trim()===' + JSON.stringify(zh ? '上一页' : 'Previous'))
          await until(cardHas('1–24'), 'first page range 1–24')
          assert.equal(await evaluate(svcSeqExpr), svcSeq1)
          assert.equal(await evaluate(stSeqExpr), stSeq1)
        }

        // 14 widths + both sidebars
        await evaluate('(' + cardExpr + ').scrollIntoView({block:"start"})')
        for (const width of [1590, 1536, 1535, 1340, 1024, 1023, 920, 780, 761, 760, 640, 561, 560, 480]) {
          await resize(width)
          await layout('security', language, theme, cardExpr)
          if ((width === 1340 && n === 0) || (width === 480 && n === 4) || (width === 1590 && n === 2)) {
            await screenshot('persistence_security_' + width)
          }
        }
        await resize(1340)
        const toggle = zh ? 'button[aria-label="折叠侧边栏"]' : 'button[aria-label="Toggle sidebar"]'
        await click(toggle)
        await layout('security_collapsed', language, theme, cardExpr)
        await click(toggle)

        // Clear results -> verify 6-key op:"clear"
        const clearMark = commands.length
        await cardPress('b.innerText.trim()===' + JSON.stringify(zh ? '清除结果' : 'Clear results'))
        await persistenceEmpty()
        const clearCmds = commands.slice(clearMark).map(r => JSON.parse(r)).filter(c => c.command === 'shared-persistence' && c.op === 'clear')
        assert(clearCmds.length >= 1)
        assert.deepEqual(Object.keys(clearCmds[clearCmds.length - 1]).sort(), ['command', 'op', 'sample', 'securityPid', 'servicesPid', 'startupPid'])
        assertZeroPersistenceWrites()
        console.log('PASS PERSISTENCE_VIEW', language, theme, svcSeq1, stSeq1, 'open, filter, flaggedOnly, page, clear, 14 widths, both sidebars')
        n++
      }
    }

    // 4. Pause, resume, single-source deselection (Startup-only fallback), and Stop
    await command('set-language', { language: 'en' })
    await call('Page.reload', {})
    await wait(780)
    await until('!!document.querySelector(\'a[href="/settings"]\')', 'shell before pause')
    await goActivityRoute('security')
    await cardPress('b.innerText.trim()==="Check services & startup"')
    await until('Number(' + svcSeqExpr + ')>0 && Number(' + stSeqExpr + ')>0', 'loaded before pause')
    await click('a[href="/service"]')
    await press('Pause')
    await goActivityRoute('security')
    await persistenceEmpty()
    await until(cardHas('Start or resume live monitoring.'), 'pause guidance')
    const pausedReply = await commandRaw('shared-persistence', { op: 'open', ...idObj, kind: 'all' })
    assert(pausedReply?.[0] === 400 || pausedReply?.[0] === 403)
    await click('a[href="/service"]')
    await press('Resume')
    await until('fetch("/state").then(r=>r.json()).then(s=>["strata.security","strata.services","strata.startup"].every(id=>s.plugins.find(p=>p.id===id)?.phase==="running"))', 'three providers resumed')
    const resumed = pids(await state())
    assert(resumed.every(p => p > 0) && new Set(resumed).size === 3)

    // Disable strata.services -> verify Startup-only check succeeds with servicesPid: null
    await click('a[href="/plugins"]')
    await select('strata.services', false)
    await goActivityRoute('security')
    await until(cardHas('Turn on StrataServices in Plugins'), 'services disabled guide')
    const singleMark = commands.length
    await cardPress('b.innerText.trim()==="Check services & startup"')
    await until('Number(' + stSeqExpr + ')>0', 'startup-only sample loaded')
    assert(!await evaluate(svcSeqExpr), 'services sequence must be absent when StrataServices is disabled')
    const singleOpen = commands.slice(singleMark).map(r => JSON.parse(r)).filter(c => c.command === 'shared-persistence' && c.op === 'open')
    assert(singleOpen.length >= 1)
    assert.equal(singleOpen[singleOpen.length - 1].servicesPid, null)
    assert.equal(singleOpen[singleOpen.length - 1].startupPid, resumed[2])
    await cardPress('b.innerText.trim()==="Clear results"')
    await persistenceEmpty()

    assertNoEnableGrant()
    assertZeroPersistenceWrites()
    await click('a[href="/service"]')
    await press('Stop')
    console.log('PASS /activity/security persistence view, pause/resume, single-source fallback and zero enable/grant')
    assert.equal(errors.length, 0, JSON.stringify(errors))
  } else {
    // route === 'dependencies'
    const ids = ['strata.process', 'strata.dependency', 'strata.services', 'strata.startup']
    const pids = s => ids.map(pluginId => report(s, pluginId).pid)
    const depCardExpr = 'document.querySelector("main [data-kind]")'
    const depSvcSeqExpr = '(document.querySelector("main")?.innerText.match(/(?:Services sample|服务样本) #([0-9]+)/)?.[1] || "")'
    const depStSeqExpr = '(document.querySelector("main")?.innerText.match(/(?:Startup sample|启动项样本) #([0-9]+)/)?.[1] || "")'
    const depProcSeqExpr = '(document.querySelector("main")?.innerText.match(/(?:Process sample|进程样本) #([0-9]+)/)?.[1] || "")'
    const toggleLabelCheckbox = async (labelRe, expectedBefore) => {
      const box = 'Array.from(document.querySelectorAll("main label")).find(l=>' + labelRe + '.test(l.innerText))?.querySelector(\'[role="checkbox"]\')'
      await until('!!(' + box + ') && !(' + box + ').disabled', 'checkbox ' + labelRe)
      if (expectedBefore) {
        assert.equal(await evaluate('(' + box + ').dataset.state'), expectedBefore)
      }
      await evaluate('(()=>{const e=' + box + ';e.scrollIntoView({block:"center"});e.click()})()')
      await wait(250)
    }

    // 1. Preconditions on /activity/dependencies + enable all 4 plugins
    const preMark = commands.length
    await goActivityRoute('dependencies')
    await wait(900)
    assert.equal(commands.slice(preMark).filter(b => b.includes('"shared-dependencies"')).length, 0)
    await until(has('Enable StrataProcess and StrataDependency in Plugins.'), 'dependency preconditions')
    await click('a[href="/plugins"]')
    for (const pluginId of ids) {
      await select(pluginId)
      if (pluginId === 'strata.services' || pluginId === 'strata.startup') {
        assert(await evaluate('!!document.querySelector(\'main a[href="/activity/dependencies"]\')'), pluginId + ' missing /activity/dependencies link')
        assert(await evaluate('!!document.querySelector(\'main a[href="/activity/security"]\')'), pluginId + ' missing /activity/security link')
      }
    }
    await click('a[href="/service"]')
    await press('Live')
    await until('fetch("/state").then(r=>r.json()).then(s=>["strata.process","strata.dependency","strata.services","strata.startup"].every(id=>s.plugins.find(p=>p.id===id)?.phase==="running"))', 'four dependency providers live')
    const before = pids(await state())
    assert(before.every(p => p > 0) && new Set(before).size === 4)
    const [procPid, depPid, svcPid, stPid] = before

    // 2. Direct API contract: 5-key vs 7-key shared-dependencies
    const programs = await command('shared-dependencies', { op: 'programs', sourcePid: procPid, dependencyPid: depPid })
    assert(Array.isArray(programs.paths) && programs.paths.length >= 1, 'view-probe not in programs: ' + JSON.stringify(programs))
    const chosen = [programs.paths.find(p => p.toLowerCase().includes('view-probe')) || programs.paths[0]]
    const badSeven = await commandRaw('shared-dependencies', {
      op: 'trace', sourcePid: procPid, dependencyPid: depPid, paths: chosen, servicesPid: null, startupPid: null,
    })
    assert.equal(badSeven?.[0], 403, '7-key trace with both null optional PIDs must be 403')
    const pureTrace = await command('shared-dependencies', {
      op: 'trace', sourcePid: procPid, dependencyPid: depPid, paths: chosen,
    })
    assert(!('servicesSequence' in pureTrace) || pureTrace.servicesSequence === null)
    assert(!('startupSequence' in pureTrace) || pureTrace.startupSequence === null)
    assert.equal((await command('shared-dependencies', { op: 'clear', sourcePid: procPid, dependencyPid: depPid, sample: pureTrace.sample })).ok, true)

    const sharedTrace = await command('shared-dependencies', {
      op: 'trace', sourcePid: procPid, dependencyPid: depPid, paths: chosen, servicesPid: svcPid, startupPid: stPid,
    })
    assert(/^[1-9]\d*$/.test(sharedTrace.servicesSequence))
    assert(/^[1-9]\d*$/.test(sharedTrace.startupSequence))
    assert(['windows', 'host_files', 'partial'].includes(sharedTrace.startup))
    const sharedPage = await command('shared-dependencies', {
      op: 'page', sourcePid: procPid, dependencyPid: depPid, paths: chosen, sample: sharedTrace.sample, offset: 0,
    })
    assert.equal(sharedPage.servicesSequence, sharedTrace.servicesSequence)
    assert.equal(sharedPage.startupSequence, sharedTrace.startupSequence)
    assert.equal((await command('shared-dependencies', { op: 'clear', sourcePid: procPid, dependencyPid: depPid, sample: sharedTrace.sample })).ok, true)
    assertZeroPersistenceWrites()
    console.log('PASS DEPENDENCY_SHARED contract', sharedTrace.processSequence, sharedTrace.servicesSequence, sharedTrace.startupSequence, sharedTrace.startup)

    // 3. Bilingual (en, zh-CN) x 3 themes x 14 widths x both sidebars
    let n = 0
    for (const language of ['en', 'zh-CN']) {
      await command('set-language', { language })
      for (const theme of ['black-acrylic', 'white-acrylic', 'liquid-glass']) {
        const zh = language !== 'en'
        await command('set-theme', { theme })
        await call('Page.reload', {})
        await wait(780)
        await until('!!document.querySelector(\'a[href="/settings"]\')', 'shell after reload')
        await resize(1340)
        const mountMark = commands.length
        await goActivityRoute('dependencies')
        await wait(850)
        assert.equal(commands.slice(mountMark).filter(b => b.includes('"shared-dependencies"')).length, 0)

        await press(zh ? '列出运行程序' : 'List running programs')
        const progBox = 'document.querySelector(\'main [role="checkbox"][aria-label*="view-probe"]\')'
        await until('!!(' + progBox + ') && !(' + progBox + ').disabled', 'view-probe checkbox')
        await evaluate('(' + progBox + ').click()')
        await wait(250)

        // Optional shared Services & Startup checkboxes must default to unchecked
        await toggleLabelCheckbox(zh ? '/复用 StrataServices/' : '/Reuse StrataServices/', 'unchecked')
        await toggleLabelCheckbox(zh ? '/关联 StrataStartup/' : '/Link StrataStartup/', 'unchecked')

        const traceMark = commands.length
        await press(zh ? '检查依赖' : 'Check dependencies')
        await until('Number(' + depProcSeqExpr + ')>0 && Number(' + depSvcSeqExpr + ')>0 && Number(' + depStSeqExpr + ')>0', 'shared dependency result')
        const traceCmds = commands.slice(traceMark).map(r => JSON.parse(r)).filter(c => c.command === 'shared-dependencies' && c.op === 'trace')
        assert(traceCmds.length >= 1)
        const lastTrace = traceCmds[traceCmds.length - 1]
        assert.deepEqual(Object.keys(lastTrace).sort(), ['command', 'dependencyPid', 'op', 'paths', 'servicesPid', 'sourcePid', 'startupPid'])
        assert.equal(lastTrace.servicesPid, svcPid)
        assert.equal(lastTrace.startupPid, stPid)
        assert(await evaluate(has(zh ? '关联启动项与计划任务' : 'Related startup items and scheduled tasks')))

        for (const width of [1590, 1536, 1535, 1340, 1024, 1023, 920, 780, 761, 760, 640, 561, 560, 480]) {
          await resize(width)
          await layout('dependencies', language, theme, depCardExpr)
          if ((width === 1340 && n === 0) || (width === 480 && n === 4) || (width === 1590 && n === 2)) {
            await screenshot('persistence_dependencies_' + width)
          }
        }
        await resize(1340)
        const toggle = zh ? 'button[aria-label="折叠侧边栏"]' : 'button[aria-label="Toggle sidebar"]'
        await click(toggle)
        await layout('dependencies_collapsed', language, theme, depCardExpr)
        await click(toggle)

        const clearMark = commands.length
        await press(zh ? '清除选择和结果' : 'Clear selection and results')
        await until('!(' + depProcSeqExpr + ')', 'dependency results cleared')
        assert(commands.slice(clearMark).map(r => JSON.parse(r)).some(c => c.command === 'shared-dependencies' && c.op === 'clear'))
        assertZeroPersistenceWrites()
        console.log('PASS DEPENDENCY_VIEW', language, theme, '7-key trace, Services+Startup reuse, clear, 14 widths, both sidebars')
        n++
      }
    }

    // 4. Disabling optional StrataServices must not break pure 5-key Process+Dependency query
    await command('set-language', { language: 'en' })
    await call('Page.reload', {})
    await wait(780)
    await until('!!document.querySelector(\'a[href="/settings"]\')', 'shell before optional isolate')
    await click('a[href="/plugins"]')
    await select('strata.services', false)
    await goActivityRoute('dependencies')
    await until(has('Turn on StrataServices in Plugins'), 'optional services off guide')
    await press('List running programs')
    const progBox = 'document.querySelector(\'main [role="checkbox"][aria-label*="view-probe"]\')'
    await until('!!(' + progBox + ') && !(' + progBox + ').disabled', 'view-probe for pure 5-key')
    await evaluate('(' + progBox + ').click()')
    await wait(250)
    const pureMark = commands.length
    await press('Check dependencies')
    await until('Number(' + depProcSeqExpr + ')>0', 'pure 5-key result')
    assert(!await evaluate(depSvcSeqExpr), 'pure 5-key must not display services sequence')
    const pureCmds = commands.slice(pureMark).map(r => JSON.parse(r)).filter(c => c.command === 'shared-dependencies' && c.op === 'trace')
    assert(pureCmds.length >= 1)
    assert.deepEqual(Object.keys(pureCmds[pureCmds.length - 1]).sort(), ['command', 'dependencyPid', 'op', 'paths', 'sourcePid'])
    await press('Clear selection and results')

    assertNoEnableGrant()
    assertZeroPersistenceWrites()
    await click('a[href="/service"]')
    await press('Stop')
    console.log('PASS /activity/dependencies optional shared Services/Startup reuse, isolation and zero enable/grant')
    assert.equal(errors.length, 0, JSON.stringify(errors))
  }
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
  if (probe) {
    try { probe.stdin?.end() } catch {}
    probe.kill()
  }
}
