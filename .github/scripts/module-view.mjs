// Disposable, no-token CI host. Limit test control to the loopback WebView2 of this test process.
// AG-65 PLATFORM_ISOLATION.md reviewed at 91df18b0411ade04842ea3e2e488c44631613329.
import { spawn, execFileSync } from 'node:child_process'
import { setTimeout as wait } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { createInterface } from 'node:readline'
import { once } from 'node:events'
import fs from 'node:fs'
import path from 'node:path'

const linux = process.platform === 'linux'
const route = process.env.TEST_ROUTE || 'security'
assert(route==='market', 'unexpected TEST_ROUTE: ' + route)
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

  const inProcess = ['strata.trace','strata.registry','strata.env']
  const first = await state()
  assert.equal(first.plugins.length, 25)
  const targets = first.plugins.map(p=>p.id).filter(id=>id!=='strata.rescue' && (!linux || !inProcess.includes(id)))
  assert.equal(targets.length, linux ? 21 : 24)
  const stable = (s, id) => report(s,id)?.phase==='running' && report(s,id)?.enabled
  const rescueOff = s => {
    const rescue=report(s, 'strata.rescue')
    assert.equal(rescue.enabled,false)
    assert.equal(rescue.pid,null)
    assert(!s.onboarding.optedIn.includes('strata.rescue'))
  }
  const reloadBtn = 'Array.from(document.querySelectorAll("#plugin-details button")).find(b=>["Reload","热重载"].includes(b.innerText.trim()))'
  await click('a[href="/plugins"]')
  for (const id of targets) {
    console.log('SELECT',id)
    await select(id)
  }
  rescueOff(await state())
  await click('a[href="/service"]')
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>'+JSON.stringify(targets)+'.every(id=>s.plugins.some(p=>p.id===id && p.phase==="running")))', 'all applicable monitors started')
  await click('a[href="/plugins"]')
  let snapshot = await state()
  for(const id of targets){
    console.log('RELOAD',id)
    await choose(id)
    const before = report(snapshot,id)
    assert(stable(snapshot,id))
    await until('!!('+reloadBtn+') && !('+reloadBtn+').disabled',id+' reload button')
    const start = commands.length
    await press('Reload')
    await until(has('Reloaded '+before.name+' ('),id+' visible confirmation')
    const loadRequests=commands.slice(start).map(str=>JSON.parse(str)).filter(body=>body.command==='reload-plugin')
    assert.deepEqual(loadRequests,[{command:'reload-plugin',plugin:id}])
    const fresh=await state()
    rescueOff(fresh)
    for(const sibling of targets) {
      assert(stable(fresh,sibling),sibling+' stopped unexpectedly')
      const a=report(snapshot,sibling),b=report(fresh,sibling)
      assert.deepEqual(a.grants,b.grants)
      if(sibling===id && !inProcess.includes(id)){assert(b.pid>0);assert.notEqual(a.pid,b.pid)}
      else assert.equal(a.pid,b.pid)
    }
    snapshot=fresh
    console.log('PASS RELOAD', id)
  }
  assert.equal(await evaluate('Array.from(document.querySelectorAll(".ws-plugin-tile")).some(e=>e.innerText.includes("StrataRescue"))'),false)
  await until('Array.from(document.querySelectorAll("main *")).some(el=>(el.getAttribute("aria-label")==="StrataRescue" && el.getAttribute("aria-checked")==="false") || !!el.shadowRoot?.querySelector(\'[aria-label="StrataRescue"][aria-checked="false"]\'))', 'separate rescue switch')
  assert.equal(snapshot.onboarding.rescue,false)
  assert.equal((await commandRaw('reload-plugin',{plugin:'strata.rescue'}))[0],403)
  rescueOff(await state())
  assertNoEnableGrant()
  console.log('PASS MODULES',targets.length,'no sibling restart or extra grant, rescue off')
  for(const language of ['en','zh-CN']){
    await command('set-language',{language})
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(780)
      await until('!!document.querySelector(\'a[href="/settings"]\')','shell after reload')
      await resize(1340)
      await click('a[href="/plugins"]')
      await choose('strata.pulse')
      await until('!!('+reloadBtn+') && !('+reloadBtn+').disabled','reload available')
      for(const w of [1340,1024,834,720,480,390]){
        await resize(w)
        await layout('plugins',language,theme,'document.querySelector("#plugin-details")')
      }
      console.log('PASS MARKET',language,theme)
      const entryPid = report(await state(),'strata.net').pid
      const beforeEntry = await command('net-stats-status',{pid:entryPid})
      assert.match(beforeEntry.observations,/^\d+$/)
      const startNetworkCommands = commands.length
      await resize(1340)
      await click('a[href="/network"]')
      const statCard='Array.from(document.querySelectorAll("main h2")).find(e=>["网络累计计数","Network counters"].includes(e.innerText.trim()))?.closest(".ws-page-head")'
      const expectCounter = label => until('('+statCard+')?.querySelector("[role=status]")?.innerText.trim()==='+JSON.stringify(label),label)
      const zh=language==='zh-CN'
      const pendingLabel=zh?'待保存':'Pending'
      const savedLabel=zh?'已保存':'Saved'
      await expectCounter(pendingLabel)
      const prev=await evaluate('('+statCard+').querySelector(".ws-num").innerText')
      assert.match(prev,/\d+/)
      const sizes=[1340,1024,834,720,480,390]
      for(const w of sizes){
        await resize(w)
        await layout('network counters',language,theme,statCard)
      }
      await click('main details:has(.ws-pre) summary')
      await until('!!document.querySelector("main details[open] .ws-pre")','raw details open')
      const rawCounts=await evaluate('(()=>{const e=document.querySelector("main details[open] .ws-pre");const raw=JSON.parse(e.textContent);return [raw.ok,raw.stats_state,e.clientWidth>=e.scrollWidth-2]})()')
      assert.deepEqual(rawCounts,[true,"pending",true])
      await layout("raw network response",language,theme,statCard)
      await click('main details[open]:has(.ws-pre) summary')
      const context = await state()
      const observedPid=report(context,'strata.net').pid
      const preSave=await command('net-stats-status',{pid:observedPid})
      assert.equal(entryPid,observedPid)
      assert.equal(preSave.state,'pending')
      assert.equal(BigInt(preSave.observations),BigInt(beforeEntry.observations)+1n, 'Each visit must count exactly one observation')
      console.log('NET TOTAL +1',language,theme)
      assert(preSave.since && preSave.observations===prev.match(/\d+/)[0])
      const folder=path.resolve(process.env.RUNNER_TEMP,'saved-history')
      assert(context.user&&path.basename(context.user)===context.user)
      const dir=path.resolve(folder,context.user,'plugins','state','strata.net')
      assert(dir.startsWith(folder+path.sep)&&!dir.includes('..'))
      const file=path.join(dir,'stats.json'), aside=path.join(dir,'ci-held-stats')
      assert.equal(process.env.GITHUB_ACTIONS,'true')
      assert(!fs.existsSync(aside))
      const original=fs.readFileSync(file)
      fs.renameSync(file,aside)
      try {
        await press(zh?'立即保存':'Save now')
        await expectCounter(zh?'保存失败，计数仍在内存中':'Save failed. Counts remain in memory.')
        const pending=await command('net-stats-status',{pid:observedPid})
        assert.equal(pending.state,'failed')
        assert.equal(pending.observations,preSave.observations)
        assert.equal(pending.since,preSave.since)
        assert.equal(fs.existsSync(file),false)
        assert.deepEqual(fs.readFileSync(aside),original)
        assert(!fs.readdirSync(dir).some(v=>v.endsWith('.tmp')))
      } finally {
        if (!fs.existsSync(file)) fs.renameSync(aside,file)
      }
      console.log('PASS NET FAILURE RETAINED',language,theme)
      const firstCommand=commands.length
      await press(zh?'立即保存':'Save now')
      await expectCounter(savedLabel)
      await press(zh?'刷新状态':'Refresh status')
      await expectCounter(savedLabel)
      assert.equal(await evaluate('('+statCard+').querySelector(".ws-num").innerText'),prev)
      const requests=commands.slice(firstCommand).map(v=>JSON.parse(v)).filter(r=>r.command.startsWith('net-'))
      const id=report(await state(),'strata.net').pid
      assert.deepEqual(requests,[{command:'net-save-stats',pid:id},{command:'net-stats-status',pid:id}])
      const response=await command('net-stats-status',{pid:id})
      assert.equal(response.state,'saved')
      assert.equal(response.observations,prev.match(/\d+/)[0])
      assert.equal(JSON.parse(fs.readFileSync(file,'utf8')).observations.toString(),response.observations)
      const observationCalls = commands.slice(startNetworkCommands).map(v=>JSON.parse(v)).filter(c=>c.command==='net-query')
      console.log('ENTRY QUERIES',language,theme,observationCalls.length,observationCalls.map(c=>c.capability).join(','))
      assert.deepEqual(observationCalls.map(c=>c.capability),['net.observe'],'Each visit must sample exactly once')
      console.log('PASS NET SAVE',language,theme,sizes.length)
    }
  }
  await command('set-language',{language:'en'})
  await call('Page.reload',{})
  await wait(780)
  await resize(1340)
  await click('a[href="/service"]')
  await press('Stop')
  rescueOff(await state())
  assertNoEnableGrant()
  assert.equal(errors.length,0,JSON.stringify(errors))
  console.log('PASS PLUGIN WORKFLOW')
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
  if (probe) {
    try { probe.stdin?.end() } catch {}
    probe.kill()
  }
}
