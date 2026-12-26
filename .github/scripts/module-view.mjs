// Disposable, no-token CI host. Limit test control to the loopback WebView2 of this test process.
// AG-65 PLATFORM_ISOLATION.md reviewed at 827a5b54d6ced8cf466211c4e6ab376ac5ab2799.
import { spawn, execFileSync } from 'node:child_process'
import { setTimeout as wait } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { createInterface } from 'node:readline'
import { once } from 'node:events'
import fs from 'node:fs'
import path from 'node:path'

const linux = process.platform === 'linux'
const route = process.env.TEST_ROUTE || 'disks'
assert(['disks', 'storage'].includes(route), 'unexpected TEST_ROUTE: ' + route)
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
      errors.push([response.method, response.params.type, (response.params.args || []).map(a => a.value ?? a.description ?? '').join(' ').slice(0, 160)])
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
  const layout = async (phase, language, theme) => {
    const report = await evaluate(`(()=>{
      const main=document.querySelector("main");
      const mRect=main.getBoundingClientRect();
      const sel="section,div.glass,dl,dd,dt,button,p,pre,input,summary,table,th,td";
      let overflow=Array.from(main.querySelectorAll(sel))
        .filter(e=>!(e.matches("table,th,td") && e.closest("[data-slot=table-container]")))
        .filter(e=>e.getBoundingClientRect().width && (
          e.clientWidth+2<e.scrollWidth ||
          e.getBoundingClientRect().right>mRect.right+2 ||
          e.getBoundingClientRect().left<mRect.left-2
        ))
        .map(e=>[e.tagName,e.id,e.className,e.clientWidth,e.scrollWidth,e.innerText.slice(0,42)])
        .slice(0,6);
      const readingDl=Array.from(main.querySelectorAll("dl")).find(e=>/Drives \\/ volumes|物理盘 \\/ 逻辑卷/.test(e.innerText));
      const card=readingDl?.closest("[data-kind]");
      const cardOverflow=card?Array.from(card.querySelectorAll("*")).filter(e=>e.getBoundingClientRect().width && (
        e.clientWidth+2<e.scrollWidth ||
        e.getBoundingClientRect().right>mRect.right+2 ||
        e.getBoundingClientRect().left<mRect.left-2
      )).map(e=>[e.tagName,e.className,e.clientWidth,e.scrollWidth,e.innerText.slice(0,42)]).slice(0,6):[];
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
    assert.equal(report.theme, theme)
    assert.equal(report.language, language)
    assert(report.width >= report.doc && report.content <= report.area + 2 && !report.overflow.length, phase + ' ' + JSON.stringify(report))
  }

  const ids = ['strata.disk', 'strata.pulse']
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

  const targetHref = route === 'storage' ? 'a[href="/storage"]' : 'a[href="/disks"]'
  const otherHref = route === 'storage' ? 'main a[href="/disks"]' : 'main a[href="/storage"]'
  const service = 'a[href="/service"]'
  const plugins = 'a[href="/plugins"]'
  const readings = 'Array.from(document.querySelectorAll("main dl")).find(e=>/Drives \\/ volumes|物理盘 \\/ 逻辑卷/.test(e.innerText))'
  const diskSeqExpr = '(document.querySelector("main")?.innerText.match(/Disk (?:sample|采样) #([0-9]+) · /)?.[1] || "")'
  const pulseSeqExpr = '(document.querySelector("main")?.innerText.match(/Pulse (?:sample|采样) #([0-9]+) · /)?.[1] || "")'
  const checkedExpr = zh => has(zh ? '核查时间' : 'Checked')

  const waitPulse = async () => {
    for (let i = 0; i < 60; i++) {
      const r = await command('pulse-query')
      if (r.sample && typeof r.sample.sequence === 'string') return r
      await wait(150)
    }
    throw new Error('Pulse did not emit an identified frame')
  }

  const empty = async () => {
    assert(!await evaluate('!!(' + readings + ')'), 'disk preview <dl> should be cleared')
    assert(!await evaluate(diskSeqExpr), 'disk sequence status should be cleared')
    assert(!await evaluate(pulseSeqExpr), 'pulse sequence status should be cleared')
  }

  const validatePayload = (data, expectedIds) => {
    const topKeys = ['sourcePid', 'pulsePid', 'requests', 'diskSequence', 'diskSampledNs', 'pulseSequence', 'pulseSampledNs', 'checkedNs', 'pulse', 'disk', 'storage']
    assert.deepEqual(Object.keys(data).sort(), [...topKeys].sort())
    assert.equal(data.sourcePid, expectedIds[0])
    assert.equal(data.pulsePid, expectedIds[1])
    assert(Number.isInteger(data.requests) && data.requests >= 1 && data.requests <= 16)
    assert(/^[1-9]\d*$/.test(data.diskSequence))
    assert(/^(0|[1-9]\d*)$/.test(data.diskSampledNs))
    assert(/^[1-9]\d*$/.test(data.pulseSequence))
    assert(/^(0|[1-9]\d*)$/.test(data.pulseSampledNs))
    assert(/^(0|[1-9]\d*)$/.test(data.checkedNs))
    assert(BigInt(data.checkedNs) >= BigInt(data.pulseSampledNs))
    const p = data.pulse
    assert(['pending', 'saved', 'live_only', 'failed', 'gap', 'unknown'].includes(p.storage))
    assert.equal(p.measured + p.cached + p.unavailable, 8)
    assert(p.cached >= 0 && p.cached <= 2)
    const d = data.disk
    assert(Number.isInteger(d.drives) && d.drives >= 0 && d.drives <= 64)
    assert(Number.isInteger(d.volumes) && d.volumes >= 0 && d.volumes <= 64)
    assert(BigInt(d.volFreeBytes) <= BigInt(d.volTotalBytes))
    assert(typeof d.smartCached === 'boolean' && typeof d.vaultLocked === 'boolean')
    assert(['ok', 'inaccessible', 'unsupported'].includes(d.osWrite.state))
    assert.equal(d.osWrite.value !== null, d.osWrite.state === 'ok')
    assert(!('os_err' in d.osWrite))
    assert(['ok', 'cached', 'inaccessible', 'unsupported'].includes(d.smartWrite.state))
    assert.equal(d.smartWrite.value !== null, d.smartWrite.state === 'ok' || d.smartWrite.state === 'cached')
    assert(!('os_err' in d.smartWrite))
    assert(Array.isArray(d.warnCodes))
    const s = data.storage
    assert.deepEqual(Object.keys(s).sort(), [
      'captureArmedBytes', 'capturePending', 'captureUsageBytes',
      'hasProposal', 'logsArmedBytes', 'logsPending', 'logsUsageBytes', 'pending',
    ])
    assert(BigInt(s.captureArmedBytes) >= 1n && BigInt(s.logsArmedBytes) >= 1n)
    assert.equal(s.pending, s.capturePending || s.logsPending)
    for (const forbidden of ['proposal_id', 'proposal', 'id', 'logs', 'os_err']) {
      assert(!(forbidden in s), 'storage leaked ' + forbidden)
    }
  }

  const show = async (zh = false, expectedIds = null) => {
    const beforeClick = commands.length
    await press(zh ? '预览磁盘与存储状态' : 'Preview disk & storage status')
    await until('!!(' + readings + ') && Number(' + diskSeqExpr + ')>0 && Number(' + pulseSeqExpr + ')>0', 'disk preview')
    const sent = commands.slice(beforeClick).map(raw => JSON.parse(raw)).filter(c => c.command === 'disk-preview')
    assert(sent.length >= 1, 'expected POST /command disk-preview after click')
    const last = sent[sent.length - 1]
    assert.deepEqual(Object.keys(last).sort(), ['command', 'pulsePid', 'sourcePid'])
    if (expectedIds) {
      assert.equal(last.sourcePid, expectedIds[0])
      assert.equal(last.pulsePid, expectedIds[1])
    }
    const rows = await evaluate('Array.from((' + readings + ').querySelectorAll("dd"), e=>e.innerText)')
    assert.equal(rows.length, 10, JSON.stringify(rows))
    assert(rows[0].includes(' / ') && rows[0].includes(' · '), JSON.stringify(rows))
    assert(rows[1].includes(' / ') && rows[2].includes(' / '), JSON.stringify(rows))
    assert(rows[3].length > 0 && rows[4].length > 0 && rows[5].includes(' / '), JSON.stringify(rows))
    const pulseTriple = rows[6].split(' · ')[0].split(' / ').map(Number)
    assert.equal(pulseTriple.length, 3, JSON.stringify(rows))
    assert.equal(pulseTriple.reduce((a, b) => a + b, 0), 8, JSON.stringify(rows))
    assert(pulseTriple[1] >= 0 && pulseTriple[1] <= 2, JSON.stringify(rows))
    assert(rows[7].includes(' / ') && rows[8].includes(' / ') && rows[9].includes(' · '), JSON.stringify(rows))
    assert(await evaluate(checkedExpr(zh)), 'checked timestamp label missing')
    assert(await evaluate(has(zh ? '本次采样供 1 个请求使用' : '1 request')), 'request count badge missing')
    assert(await evaluate('!!document.querySelector(' + JSON.stringify(otherHref) + ')'), 'cross-link missing: ' + otherHref)
    assert(await evaluate('!!document.querySelector(\'main a[href="/telemetry"]\')'), 'telemetry cross-link missing')
    return {
      diskSeq: Number(await evaluate(diskSeqExpr)),
      pulseSeq: Number(await evaluate(pulseSeqExpr)),
    }
  }

  // 1. Preconditions + verify /storage emits zero automatic commands on mount
  await click(service)
  const preMark = commands.length
  await click(targetHref)
  await wait(1000)
  if (route === 'storage') {
    assert.equal(commands.slice(preMark).length, 0, 'unexpected /storage auto command before enable: ' + JSON.stringify(commands.slice(preMark)))
  } else {
    assert.equal(commands.slice(preMark).filter(b => b.includes('"disk-preview"')).length, 0)
  }
  await empty()
  await until(has('Turn on StrataDisk and StrataPulse in Plugins.'), 'preconditions')
  await click('main a[href="/plugins"]')
  for (const pluginId of ids) await select(pluginId)
  await click(service)
  const midMark = commands.length
  await click(targetHref)
  await wait(900)
  if (route === 'storage') {
    assert.equal(commands.slice(midMark).length, 0, 'unexpected /storage auto command before live: ' + JSON.stringify(commands.slice(midMark)))
  }
  await until(has('Start or resume live monitoring.'), 'launch guidance')
  await click('main a[href="/service"]')
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>["strata.disk","strata.pulse"].every(id=>s.plugins.find(p=>p.id===id)?.phase==="running"))', 'Disk and Pulse live')
  const before = pids(await state())
  assert(before.every(p => p > 0) && before[0] !== before[1])
  await waitPulse()

  // 2. Direct API contract + invalid request 403 matrix + zero-write file check
  const direct = await command('disk-preview', { sourcePid: before[0], pulsePid: before[1] })
  validatePayload(direct, before)
  for (const bad of [
    { sourcePid: 0, pulsePid: before[1] },
    { sourcePid: before[0], pulsePid: 0 },
    { sourcePid: before[0], pulsePid: before[0] },
    { sourcePid: before[0], pulsePid: before[1], extra: 1 },
  ]) {
    const rejected = await commandRaw('disk-preview', bad)
    assert.equal(rejected?.[0], 403, 'expected 403 for ' + JSON.stringify(bad))
  }
  const userDir = path.join(process.env.RUNNER_TEMP, 'saved-history', (await state()).user)
  const assertZeroWrites = () => {
    assert(!fs.existsSync(path.join(userDir, 'storage-alerts.json')), 'storage-alerts.json should not be created')
    assert(!fs.existsSync(path.join(userDir, 'plugins', 'state', 'strata.disk', 'stats.json')), 'strata.disk stats.json should not be created')
  }
  assertZeroWrites()
  console.log('PASS DISK_PREVIEW contract', direct.diskSequence, direct.pulseSequence, direct.disk.drives, direct.disk.volumes)

  // 3. Bilingual (en, zh-CN) x 3 themes x 14 widths x both sidebar states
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
      await click(service)
      const mountMark = commands.length
      await click(targetHref)
      await wait(1000)
      if (route === 'storage') {
        assert.equal(commands.slice(mountMark).length, 0, 'unexpected /storage auto command on mount: ' + JSON.stringify(commands.slice(mountMark)))
      } else {
        assert.equal(commands.slice(mountMark).filter(b => b.includes('"disk-preview"')).length, 0, 'unexpected /disks auto disk-preview')
      }
      await empty()
      assert.deepEqual(pids(await state()), before)
      const first = await show(zh, before)
      await wait(850)
      const next = await show(zh, before)
      assert(next.diskSeq > first.diskSeq, 'diskSequence should advance: ' + JSON.stringify([first, next]))
      assert(next.pulseSeq >= first.pulseSeq, 'pulseSequence should be non-decreasing')
      await evaluate('(' + readings + ').closest("[data-kind]").scrollIntoView({block:"start"})')
      for (const width of [1590, 1536, 1535, 1340, 1024, 1023, 920, 780, 761, 760, 640, 561, 560, 480]) {
        await resize(width)
        await layout(route, language, theme)
        if ((width === 1340 && n === 0) || (width === 480 && n === 4) || (width === 1590 && n === 2)) {
          await screenshot('disk_' + route + '_' + width)
        }
      }
      await resize(1340)
      const toggle = zh ? 'button[aria-label="折叠侧边栏"]' : 'button[aria-label="Toggle sidebar"]'
      await click(toggle)
      await layout(route + '_collapsed', language, theme)
      await click(toggle)
      await press(zh ? '清除预览' : 'Clear preview')
      await empty()
      assertZeroWrites()
      console.log('PASS DISK_PREVIEW', route, language, theme, first.diskSeq, next.diskSeq, 'ten rows, three timestamps, clear, fourteen widths and both sidebars')
      n++
    }
  }

  // 4. Cross-link navigation check, then pause, resume and provider withdrawal
  await command('set-language', { language: 'en' })
  await call('Page.reload', {})
  await wait(780)
  await until('!!document.querySelector(\'a[href="/settings"]\')', 'shell before pause')
  await click(targetHref)
  await empty()
  await show(false, before)
  if (route === 'disks') {
    await until('Array.from(document.querySelectorAll("main button")).some(b=>b.innerText.trim()==="Refresh All Disk Data" && !b.disabled)', 'disks initial load settled')
    await wait(300)
    const crossMark = commands.length
    await click('main a[href="/storage"]')
    await wait(900)
    assert.equal(commands.slice(crossMark).length, 0, 'cross-link to /storage must emit zero auto commands: ' + JSON.stringify(commands.slice(crossMark)))
    await empty()
    await click('main a[href="/disks"]')
    await empty()
    await show(false, before)
  }
  await click(service)
  await press('Pause')
  await click(targetHref)
  await empty()
  await until(has('Start or resume live monitoring.'), 'pause explanation')
  const pausedReply = await commandRaw('disk-preview', { sourcePid: before[0], pulsePid: before[1] })
  assert.equal(pausedReply?.[0], 403, 'paused disk-preview should be rejected')
  await click(service)
  await press('Resume')
  await until('fetch("/state").then(r=>r.json()).then(s=>["strata.disk","strata.pulse"].every(id=>s.plugins.find(p=>p.id===id)?.phase==="running"))', 'Disk and Pulse resumed')
  const resumed = pids(await state())
  assert(resumed.every(p => p > 0) && resumed[0] !== resumed[1])
  await waitPulse()
  await click(targetHref)
  await show(false, resumed)
  await click(plugins)
  await select('strata.disk', false)
  await click(targetHref)
  await empty()
  await until(has('Turn on StrataDisk and StrataPulse in Plugins.'), 'withdrawal guidance')
  assert.equal(report(await state(), 'strata.pulse').pid, resumed[1], 'Pulse should remain running after Disk withdrawal')
  const withdrawnReply = await commandRaw('disk-preview', { sourcePid: resumed[0], pulsePid: resumed[1] })
  assert.equal(withdrawnReply?.[0], 403, 'withdrawn disk-preview should be rejected')
  if (route === 'storage') {
    assert(!commands.some(body => /"(?:enable|grant)"/.test(body)), 'storage workflow must never send enable or grant commands')
  }
  assertZeroWrites()
  console.log('PASS pause, resume and deselect clear visible Disk previews on /' + route)
  await click(service)
  await press('Stop')
  assert.equal(errors.length, 0, JSON.stringify(errors))
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
