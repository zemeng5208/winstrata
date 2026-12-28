// Disposable, no-token CI host. Limit test control to the loopback WebView2 of this test process.
// AG-65 PLATFORM_ISOLATION.md reviewed at efc3b0aa64302b9017665a5334030ef0bb6bd67f.
import { spawn, execFileSync } from 'node:child_process'
import { setTimeout as wait } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { createInterface } from 'node:readline'
import { once } from 'node:events'
import fs from 'node:fs'
import path from 'node:path'

const linux = process.platform === 'linux'
const part = process.env.TEST_PROVIDER
assert(['net'].includes(part), 'unexpected TEST_PROVIDER: ' + part)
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

  const ids = ['strata.net']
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

  const unlock = async () => {
    await click('a[href="/settings"]')
    await input('main input[type="password"]', secret)
    await press('Unlock Vault')
    await until(has('Lock Vault'), 'unlock confirmed')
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
  assert.equal(initState.onboarding.scope.interfaces.length, 1)
  await unlock()
  await click('a[href="/plugins"]')
  for (const pluginId of ids) await select(pluginId)
  await click('a[href="/service"]')
  await evaluate(`(() => {
    let last, prev, page, head, seq = 0, n = 0, h = 0, prevState
    const json = Response.prototype.json
    Response.prototype.json = async function (...args) {
      const data = await json.apply(this,args)
      if (this.url.endsWith('/state') && data?.plugins) {
        const p = data.plugins.find(x => x.id === 'strata.net')
        const id = {user:data.user,storage:data.storage,root:data.selectedRoot,protection:data.protection,scope:data.onboarding.scope,selected:data.onboarding.optedIn.includes('strata.net'),run:data.run,paused:data.paused,pid:p?.pid,phase:p?.phase,enabled:p?.enabled,pending:p?.pending}
        const changed = prevState && Object.keys(id).filter(k=>JSON.stringify(prevState[k])!==JSON.stringify(id[k]))
        samples.push([Math.round(performance.now()-start),"state",changed||"first",data.protection.locked,data.paused,p?.phase])
        prevState = id
      }
      return data
    }
    const fetch0 = window.fetch
    window.fetch = function (url,init) {
      const c = typeof init?.body==='string' && init.body.match(/net-query|net-save-stats|net-stats-status/)
      if (c) samples.push([Math.round(performance.now()-start),c[0]])
      return fetch0.call(this,url,init)
    }
    const start = performance.now()
    const samples = window.__netSamples = []
    function snapshot(trigger) {
      const node = document.querySelector('main .ws-page-head .ws-badge-green')
      const badge = node?.innerText || ''
      const text = node?.textContent || ''
      if (prev !== node) seq++
      prev = node
      const main = document.querySelector("main")?.lastElementChild
      const title = document.querySelector("main .ws-page-head")
      if (page!==main) n++
      if (head!==title) h++
      page=main
      head=title
      const key = [n,h,location.pathname,document.hidden, badge, text, seq, document.querySelectorAll('main .ws-page-head button:disabled').length, Boolean(document.querySelector('main [role=alert]'))].join('|')
      if (last !== key && samples.length < 40) samples.push([Math.round(performance.now()-start),trigger,key])
      last = key
      return badge
    }
    window.__netProbe = snapshot
    const observer = new MutationObserver(() => snapshot("dom"))
    observer.observe(document.body, {attributes:true,childList:true,subtree:true,characterData:true})
    snapshot("start")
  })()`)
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.plugins.find(p=>p.id==="strata.net")?.phase==="running")', 'Net running')
  const net = report(await state(), 'strata.net')
  assert(net.pid > 0)
  await click('a[href="/network"]')
  const count = 'document.querySelector("main .ws-page-head .ws-badge-green")?.innerText ?? ""'
  await until('/[0-9]+ active flows/.test(window.__netProbe("probe"))', 'Net measurement')
  const measured = await evaluate(count)
  console.log('OBSERVED', measured)
  console.log('FLOWTRACE', await evaluate('JSON.stringify(window.__netSamples)'))
  await wait(1250)
  console.log('SETTLED', await evaluate('JSON.stringify(window.__netSamples)'))
  await command('pause')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.paused && s.plugins.find(p=>p.id==="strata.net")?.phase!=="running")', 'Net paused by host')
  await until('Array.from(document.querySelectorAll("main .ws-page-head button")).length===4 && Array.from(document.querySelectorAll("main .ws-page-head button")).every(b=>b.disabled)', 'Net unavailable in GUI')
  const stale = await evaluate(count)
  console.log('PAUSED active flow badge', JSON.stringify(stale))
  assert.equal(stale, '', 'Paused view cannot label a previous measurement active')
  await command('resume')
  await until('/[0-9]+ active flows/.test(' + count + ')', 'fresh read after resume')
  const beforeLock = commands.filter(s => s.includes('net-query')).length
  await wait(8200)
  await until('!(' + count + ')', 'auto-locked Net')
  assert((await state()).protection.locked)
  assert.equal(commands.filter(s => s.includes('net-query')).length, beforeLock)
  console.log('PASS auto-lock removed the live Net snapshot without any extra sampling')
  await unlock()
  await click('a[href="/service"]')
  if ((await state()).run === 'live') {
    if (!(await state()).paused) await press('Pause')
    await press('Resume')
  } else await press('Live')
  await click('a[href="/network"]')
  await until('/[0-9]+ active flows/.test(' + count + ')', 'Net recovered after unlock')
  await command('stop')
  await until('!(' + count + ')', 'stopped Net')
  console.log('PASS Net pause, resume and stop clear the active indication')
  console.log('Console exception or warning events', JSON.stringify(errors))
  assert.equal(errors.length, 0)
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
