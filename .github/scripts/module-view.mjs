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
      const sel="section,div.glass,dl,dd,dt,button,p,pre,input,summary,table,th,td,textarea";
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
      await resize(1340)
      const zh = language === 'zh-CN'
      await click('a[href="/settings"]')
      await click('a[href="/settings"]')
      const rootField = 'document.querySelector("main textarea.ws-mono[wrap=soft]")'
      await until('!!('+rootField+')','shared workspace path field')
      const pathValue = await evaluate(rootField+'.value')
      const pathSave = rootField+'.closest("label").nextElementSibling.querySelector("button")'
      const editPath = async val=>{
        await evaluate('(()=>{const t='+rootField+';Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,"value").set.call(t,'+JSON.stringify(val)+');t.dispatchEvent(new Event("input",{bubbles:true}))})()')
        await until(rootField+'.value==='+JSON.stringify(val),'path round-trip')
      }
      const longRoot = (linux?'/tmp/':'D:/')+'test-runner-folder-'.repeat(9)+'完整路径'
      await editPath(longRoot)
      await until('!'+pathSave+'.disabled','single path')
      for(const w of [1340,1024,834,720,480,390]){
        await resize(w)
        await layout('Storage path',language,theme,rootField+'.closest("[data-slot=card]")')
        assert.equal(await evaluate(rootField+'.value'),longRoot)
        assert(await evaluate(rootField+'.scrollWidth<='+rootField+'.clientWidth+2'))
      }
      await editPath(longRoot+'\nsecond')
      await until(pathSave+'.disabled && '+rootField+'.getAttribute("aria-invalid")==="true" && !!'+rootField+'.closest("label").querySelector("[role=alert]")','multiline blocked')
      await editPath(pathValue)
      await until(rootField+'.getAttribute("aria-invalid")!=="true"','restored')
      await resize(1340)
      console.log('PASS SINGLE PATH',language,theme)
      const trayTitle = zh?'隐藏到托盘后自动释放界面内存':'Auto-release UI memory when hidden to tray'
      const trayCard = 'Array.from(document.querySelectorAll("main [data-slot=card-title], main h2, main h3")).find(e=>e.innerText.trim()==='+JSON.stringify(trayTitle)+')?.closest("[data-slot=card]")'
      await until('!!('+trayCard+')','tray settings from navigation')
      const group = '('+trayCard+')?.querySelector("[role=group]")'
      const buttons = 'Array.from(('+group+').querySelectorAll("button"))'
      await until(buttons+'.length===6','all tray options')
      const initialTray = (await state()).trayRelease
      if (language==='en' && theme==='black-acrylic') {
        assert.equal(initialTray.configured,false)
        assert.equal(initialTray.delaySecs,300)
      }
      assert.equal(initialTray.supported,!linux)
      for (const w of [1340,1024,834,720,480,390]){
        await resize(w)
        await layout('Tray settings',language,theme,trayCard)
      }
      await resize(1340)
      if (linux) {
        assert(await evaluate(buttons+'.every(b=>b.disabled)'))
        assert.equal((await commandRaw('set-tray-release',{delaySecs:'immediate'}))[0],403)
        assert.equal((await commandRaw('set-tray-release',{delaySecs:45}))[0],400)
        assert.deepEqual((await state()).trayRelease,initialTray)
      } else {
        const chooseDelay = async (idx,value)=>{
          await until(buttons+'.every(b=>!b.disabled)','available delay')
          await evaluate(buttons+'['+idx+'].click()')
          await until(buttons+'['+idx+'].getAttribute("aria-pressed")==="true" && '+buttons+'.filter(b=>b.getAttribute("aria-pressed")==="true").length===1','effective delay')
          assert.equal((await state()).trayRelease.delaySecs,value)
        }
        for(const [idx,value] of [[1,60],[2,300],[3,900],[4,1800],[5,0],[0,'immediate']]) await chooseDelay(idx,value)
        await command('set-close',{close:'tray'})
      }
      console.log('PASS TRAY SETTINGS',language,theme,6,!linux)
      const card = 'Array.from(document.querySelectorAll("main h2")).find(h=>h.innerText.trim()===' + JSON.stringify(zh ? "性能历史保存" : "Performance history saving") + ')?.closest("[data-slot=card]")'
      const savePid = report(await state(),'strata.pulse').pid
      const ctrl = async () => {
        const out = await command('pulse-buffer-status',{pid:savePid})
        assert.equal(out.ok,true,JSON.stringify(out))
        return out.buffer
      }
      const label = sec => (sec/60)+(zh?' 分钟':' min')+(sec===300?(zh?'（默认）':' (default)'):'')
      const setting = (sec) => '('+card+')?.querySelector("button[aria-pressed=true]")?.innerText.trim()==='+JSON.stringify(label(sec))
      const showSettings = async (sec) => {
        await click('a[href="/settings"]')
        await until('!!document.querySelector(\'main a[href="/telemetry"]\')','collection via Settings')
        await click('main a[href="/telemetry"]')
        await until(setting(sec),'expected active period')
      }
      const expect = async (text) => until('('+card+')?.querySelector("[role=status]")?.innerText.trim()==='+JSON.stringify(text), text)
      const since = commands.length
      await showSettings(300)
      const before = await ctrl()
      assert.equal(before.status.seconds,300)
      assert.equal(before.configured,300)
      assert.equal(before.status.issue,'none')
      await press(zh?'刷新状态':'Refresh status')
      await expect(zh?'已更新状态':'Status updated')
      assert(!commands.slice(since).map(v=>JSON.parse(v).command).some(c=>c==='pulse-buffer-save'||c==='pulse-buffer-interval'))
      const sizes=[1340,1024,834,720,480,390]
      for(const w of sizes){
        await resize(w)
        await layout('Performance history saving',language,theme,card)
      }
      await resize(1340)
      const applyPeriod = async sec => {
        await press(label(sec))
        await until(setting(sec),'preview')
        await press(zh?'应用周期':'Apply interval')
        await expect(zh?'保存周期已更新':'Interval updated')
        const result = await ctrl()
        assert.equal(result.configured,sec)
        assert.equal(result.status.seconds,sec)
        assert.equal(result.status.issue,'none')
      }
      const checkChoice = async () => {
        const chosen = await evaluate(setting(60))
        const persisted = await ctrl()
        console.log('PULSE CHOICE',language,theme,chosen,persisted.configured,persisted.status.seconds)
        assert.equal(persisted.configured,300)
        assert.equal(persisted.status.seconds,300)
        assert.equal(persisted.revision,before.revision)
        assert.equal(chosen,true,'a read must preserve the unapplied interval')
      }
      await press(label(60))
      await until(setting(60),'selected preview')
      await press(zh?'刷新状态':'Refresh status')
      await expect(zh?'已更新状态':'Status updated')
      await checkChoice()
      await press(zh?'立即保存':'Save now')
      await expect(zh?'待存帧已提交':'Pending frames committed')
      await checkChoice()
      if(!linux){
        const guardedHide = async (cause, assertion) => {
          const beforeHide=await state()
          const firstRoute=await evaluate('location.pathname')
          const firstIndex=commands.length
          assert.equal(beforeHide.trayRelease.webviewState,'attached')
          assert.equal(beforeHide.trayRelease.delaySecs,'immediate')
          await command('window-close-click')
          await until('document.hidden && document.documentElement.dataset.windowHidden==="true"','hidden and suspended')
          await wait(1800)
          assert.equal((await state()).trayRelease.webviewState,'hidden_paused')
          assert.equal(commands.slice(firstIndex).map(v=>JSON.parse(v)).some(c=>c.command==='tray-ready'),false)
          assert(Number.isSafeInteger(app.pid)&&app.pid>0&&app.exitCode===null)
          execFileSync('python',['-B','-c',"import ctypes as c, sys\nfrom ctypes import wintypes as w\nu=c.WinDLL(\"user32\",use_last_error=True)\ntarget=int(sys.argv[1])\nassert target>0\nenum=c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)\nu.EnumWindows.argtypes=[enum,w.LPARAM]\nu.GetClassNameW.argtypes=[w.HWND,w.LPWSTR,c.c_int]\nu.GetWindowThreadProcessId.argtypes=[w.HWND,c.POINTER(w.DWORD)]\nu.IsWindowVisible.argtypes=[w.HWND]\nu.PostMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]\nmatches=[]\ndef owned(h):\n    pid=w.DWORD()\n    name=c.create_unicode_buffer(96)\n    return u.GetWindowThreadProcessId(h,c.byref(pid)) and pid.value==target and u.GetClassNameW(h,name,96) and name.value==\"WinStrataOfficialGui\"\n@enum\ndef inspect(h,_):\n    if owned(h): matches.append(h)\n    return True\nassert u.EnumWindows(inspect,0) and len(matches)==1, len(matches)\nh=matches[0]\nassert not u.IsWindowVisible(h) and owned(h)\nassert u.PostMessageW(h,0x8001,0,(1<<16)|0x202)\n",String(app.pid)],{stdio:'inherit'})
          await until('!document.hidden && !document.documentElement.dataset.windowHidden','restored')
          await wait(350)
          const afterRestore=await state()
          assert.equal(afterRestore.trayRelease.webviewState,'attached')
          assert.equal(afterRestore.trayRelease.releaseCount,beforeHide.trayRelease.releaseCount)
          assert.equal(await evaluate('location.pathname'),firstRoute)
          for(const id of targets) {
            assert.equal(report(afterRestore,id).pid,report(beforeHide,id).pid,id)
            assert(stable(afterRestore,id),id)
          }
          rescueOff(afterRestore)
          await until(assertion,cause)
          console.log('PASS TRAY HELD',language,theme,cause)
        }
        await until('('+card+').getAttribute("data-tray-hold")==="true"','pending choice is protected')
        await guardedHide('preview',setting(60))
        assert.equal((await ctrl()).configured,300)
        await press(label(300))
        await until('('+card+').getAttribute("data-tray-hold")!=="true"','preview cancelled')
        const toggle = () => evaluate('window.dispatchEvent(new KeyboardEvent("keydown",{key:"k",ctrlKey:true,bubbles:true}))')
        await toggle()
        const dialog = 'document.querySelector(\'[role="dialog"] input\')'
        await until('!!'+dialog,'command dialog')
        await guardedHide('dialog','!!'+dialog)
        await evaluate(dialog+'.focus()')
        await call('Input.insertText',{text:'history'})
        await until(dialog+'?.value==="history"','real edited field')
        await guardedHide('field',dialog+'?.value==="history"')
        await toggle()
        await until('!'+dialog,'dialog closed')
      }
      await press(label(300))
      await until(setting(300),'cancelled preview')
      console.log('PASS CHOICE',language,theme)
      await applyPeriod(60)
      await showSettings(60)
      await applyPeriod(1800)
      await applyPeriod(300)
      const manualStart = commands.length
      await press(zh?'立即保存':'Save now')
      await expect(zh?'待存帧已提交':'Pending frames committed')
      assert.deepEqual(commands.slice(manualStart).map(v=>JSON.parse(v)).filter(r=>r.command==='pulse-buffer-save'),[{command:'pulse-buffer-save',pid:savePid}])
      const end = await ctrl()
      assert.equal(BigInt(end.revision),BigInt(before.revision)+3n)
      assert(BigInt(end.status.confirmed)>BigInt(before.status.confirmed))
      assert(BigInt(end.status.commit)>0n)
      assert.equal(end.status.uncertainFrames,'0')
      assert.equal(end.status.missedFrames,'0')
      const u = (await state()).user
      const root = path.resolve(process.env.RUNNER_TEMP,'saved-history')
      assert.equal(process.env.GITHUB_ACTIONS,'true')
      assert(u && path.basename(u)===u)
      const dest = path.resolve(root,u,'plugins','state','strata.pulse','samples.tmp')
      assert(dest.startsWith(root+path.sep)&&!dest.includes('..'))
      assert(!fs.existsSync(dest))
      const waitForPoint = async () => {
        for (let i=0;i<35;i++) {
          const check=await ctrl()
          if(check.status.points>0) return check
          await wait(100)
        }
        throw new Error('no pending measured sample')
      }
      const fresh = await waitForPoint()
      const checkedPage = async (bounds={}) => (await command('history-v1',{request:{action:'pulse',series:'memory.total.bytes',limit:50,...bounds}})).result.points
      fs.mkdirSync(dest)
      let committedRows
      try {
        await press(zh?'立即保存':'Save now')
        await until('('+card+')?.innerText.includes('+JSON.stringify(zh?'实测点已提交':'Points are committed')+')','metadata warning')
        const held=await ctrl()
        assert.equal(held.status.issue,'metadata')
        assert(BigInt(held.status.commit)>BigInt(fresh.status.commit))
        await until('('+card+')?.innerText.includes('+JSON.stringify((zh?'提交 ':'Commit ')+held.status.commit)+')','confirmed sequence')
        console.log('PASS CONFIRMED',language,theme,held.status.commit)
        assert(BigInt(held.status.confirmed)>=BigInt(fresh.status.confirmed)+BigInt(fresh.status.frames))
        assert.equal(held.status.uncertainFrames,'0')
        const blockedPage=await command('history-v1',{request:{action:'pulse',series:'memory.total.bytes',pending_pid:savePid,limit:50}})
        assert.equal(blockedPage.ok,true)
        assert.equal(blockedPage.result.tail.blocked,true)
        assert.equal(blockedPage.result.tail.gap,false)
        committedRows=await checkedPage()
        assert(committedRows.length>0)
      } finally {
        fs.rmdirSync(dest)
      }
      await press(zh?'立即保存':'Save now')
      await expect(zh?'待存帧已提交':'Pending frames committed')
      const healed=await ctrl()
      assert.equal(healed.status.issue,'none')
      const rolling=await checkedPage()
      const old=committedRows[0]
      const latest=committedRows.at(-1)
      const rows=await checkedPage({min_unix_ns:old.unix_ns,max_unix_ns:latest.unix_ns})
      const atTime=await checkedPage({min_unix_ns:old.unix_ns,max_unix_ns:old.unix_ns})
      console.log('BOUNDED_CHECK',committedRows.length,rolling.length,rolling.some(p=>p.unix_ns===old.unix_ns),rows.length,atTime.length)
      assert.deepEqual(rows,committedRows)
      assert.deepEqual(atTime,[old])
      assert.equal(rows.filter(p=>p.unix_ns===old.unix_ns && p.value===old.value).length,1)
      assert.deepEqual(await checkedPage({min_unix_ns:latest.unix_ns,max_unix_ns:latest.unix_ns}),[latest])
      console.log('PASS PULSE METADATA',language,theme)
      await click('main a[href="/history/pulse"]')
      await until('!!document.querySelector("#history-series")','history entry')
      const result = await command('history-v1',{request:{action:'pulse',series:'memory.total.bytes',limit:5}})
      assert.equal(result.ok,true,JSON.stringify(result).slice(0,90))
      assert(result.result.points.length>0)
      const include = zh?'含待保存':'Include pending'
      const savedOnly = zh?'仅已保存':'Saved only'
      const labelSaved = zh?'已保存':'Saved'
      const labelWaiting = zh?'待保存':'Pending'
      const firstAction = zh?'检索':'Search'
      const secondAction = zh?'刷新结果':'Refresh results'
      const tableRead = 'Array.from(document.querySelectorAll("main table tbody tr")).map(t=>[t.querySelector("td p:nth-child(2)")?.innerText.trim().split(" ")[0],t.querySelector("td:nth-child(2) p")?.innerText.trim(),t.querySelector("td [data-slot=badge]")?.innerText.trim()])'
      const rowsNow = async () => evaluate(tableRead)
      const selectedMode = text => until('Array.from(document.querySelectorAll("main button[aria-pressed=true]")).some(e=>e.innerText.trim()==='+JSON.stringify(text)+')','history mode ' + text)
      await selectedMode(include)
      let opened = await ctrl()
      for(let i=0; i<70 && opened.status.frames<26; i++){
        await wait(100)
        opened=await ctrl()
      }
      assert(opened.status.frames>=26)
      const startQueries = commands.length
      await press(firstAction)
      await until('('+tableRead+').length===24','newest 24')
      const live = await rowsNow()
      assert(live.every(([t,v,mode])=>/^\d+$/.test(t)&&v&&mode===labelWaiting))
      assert.equal(new Set(live.map(([t])=>t)).size,24)
      const afterQuery = await ctrl()
      assert.equal(opened.status.confirmed,afterQuery.status.confirmed)
      assert(!commands.slice(startQueries).some(t=>JSON.parse(t).command==='pulse-buffer-save'))
      const query = commands.slice(startQueries).map(t=>JSON.parse(t)).find(r=>r.command==='history-v1'&&r.request.action==='pulse')
      assert.equal(query.request.pending_pid,savePid)
      const savedPulse = await command('pulse-buffer-save',{pid:savePid})
      assert.equal(savedPulse.buffer.status.issue,'none')
      await press(zh?'上一页':'Previous')
      await until('('+tableRead+').at(-1)?.[0]!=='+JSON.stringify(live.at(-1)[0])+' && ('+tableRead+').length>0','prior page')
      const prior = await rowsNow()
      assert(BigInt(prior.at(-1)[0])<BigInt(live[0][0]))
      await press(zh?'下一页':'Next')
      await until('('+tableRead+').at(-1)?.[0]==='+JSON.stringify(live.at(-1)[0]),'next page unchanged')
      assert.deepEqual(await rowsNow(),live)
      const resultCard = 'document.querySelector("main table")?.closest("[data-slot=card]")'
      for(const width of sizes) {
        await resize(width)
        await layout('Pulse frozen + pending',language,theme,resultCard)
      }
      await resize(1340)
      await press(secondAction)
      await until('('+tableRead+').some(r=>r[2]==='+JSON.stringify(labelSaved)+')','refreshed commits')
      await press(savedOnly)
      await selectedMode(savedOnly)
      await press(firstAction)
      await until('('+tableRead+').length===24','only committed')
      assert((await rowsNow()).every(r=>!r[2]))
      const historyQueries=commands.slice(startQueries).map(t=>JSON.parse(t)).filter(r=>r.command==='history-v1'&&r.request.action==='pulse')
      assert.equal(historyQueries.at(-1).request.pending_pid,undefined)
      await press(include)
      await selectedMode(include)
      await press(firstAction)
      await until('('+tableRead+').some(r=>r[2]==='+JSON.stringify(labelWaiting)+')','fresh pending')
      const exact = await command('history-v1',{request:{action:'pulse',series:query.request.series,
        min_unix_ns:live[0][0],max_unix_ns:live.at(-1)[0],pending_pid:savePid,limit:50}})
      assert.equal(exact.ok,true)
      assert.deepEqual(exact.result.points.map(p=>p.unix_ns),live.map(([n])=>n))
      assert(exact.result.points.every(p=>p.pending===false))
      assert.equal(exact.result.tail.count,0)
      console.log("PASS PENDING",language,theme,sizes.length,live.length)
      console.log('PASS PERIOD',language,theme,sizes.length)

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
