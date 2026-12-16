// Disposable, no-token CI host. Limit test control to the loopback WebView2 of this test process.
import { spawn, execFileSync } from 'node:child_process'
import { setTimeout as wait } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { createInterface } from 'node:readline'
import { once } from 'node:events'
const linux=process.platform==='linux'
if (linux) assert(!(await import('node:fs')).existsSync(process.env.RUNNER_TEMP+'/scratch'))
const secret = crypto.randomUUID()
execFileSync('cargo',['test','--locked','-p','winstrata-core','--test','history_seed','--','--ignored','--exact','setup_saved_history'],{stdio:'inherit',env:{...process.env,HISTORY_SECRET:secret}})
const app = spawn(linux?'target/debug/winstrata-desktop':'target/debug/winstrata-desktop.exe', [], {env: {
  ...process.env, XDG_STATE_HOME:process.env.RUNNER_TEMP+'/scratch', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=19761 --remote-debugging-address=127.0.0.1'
}})
let socket, browser
try {
  if(linux){
    const [address]=await once(createInterface({input:app.stdout}),'line')
    const u=new URL(address)
    assert(u.hostname==='127.0.0.1' && u.protocol==='http:' && u.searchParams.has('token'))
    browser=spawn('google-chrome',['--headless','--remote-debugging-port=19761','--remote-debugging-address=127.0.0.1','--user-data-dir='+process.env.RUNNER_TEMP+'/profile','--disable-background-networking','--no-first-run',address],{stdio:'ignore'})
  }
  let page
  for(let i=0; i<60 && !page; i++) {
    await wait(500)
    assert.equal(app.exitCode, null, 'desktop stopped')
    const pages = await fetch('http://127.0.0.1:19761/json/list').then(r=>r.json()).catch(()=>[])
    page=pages.find(p=>p.type==='page' && p.url.startsWith('http://127.0.0.1:'))
  }
  assert(page && new URL(page.webSocketDebuggerUrl).hostname==='127.0.0.1','WebView2 test page missing')
  socket=new WebSocket(page.webSocketDebuggerUrl)
  await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=()=>reject(new Error('test transport failed'))})
  let id=0
  const errors=[]
  const call=(method,params)=>new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>reject(new Error('timeout '+method)),12000)
    socket.onmessage=e=>{
      const response=JSON.parse(e.data)
      if(response.method==='Runtime.exceptionThrown'||(response.method==='Runtime.consoleAPICalled' && ['error','warning'].includes(response.params.type))) errors.push([response.method,response.params.type])
      if(response.id!==id) return
      clearTimeout(timer)
      if(response.error||response.result.exceptionDetails) reject(new Error('test command failed '+method))
      else resolve(response.result)
    }
    socket.send(JSON.stringify({id:++id,method,params}))
  })
  const evaluate=async expression=>(await call('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true})).result.value
  await call('Runtime.enable',{})
  const until=async (expr,label)=>{
    for(let i=0;i<48;i++){if(await evaluate(expr)) return;await wait(150)}
    console.log('Page state',await evaluate('({head:[...document.querySelectorAll("h1")].map(e=>e.innerText),rows:document.querySelectorAll("tbody tr").length,time:document.body.innerText.includes("Last read ")||document.body.innerText.includes("上次测量 ")})'))
    console.log('Visible actions',await evaluate('Array.from(document.querySelectorAll("main button,main a")).filter(e=>e.getBoundingClientRect().width>0).map(e=>e.innerText.slice(0,60)).slice(0,40)'))
    throw new Error('missing '+label)
  }
  async function click(selector) {
    const el='document.querySelector('+JSON.stringify(selector)+')'
    await until('!!'+el,selector)
    await evaluate(el+'.click()')
    await wait(350)
  }
  await until("!!document.querySelector('a[href=\"/settings\"]')","Settings")
  assert.equal(await evaluate("location.hostname==='127.0.0.1' && document.title==='WinStrata' && !document.querySelector('vite-error-overlay')"),true)
  console.log(linux?'Chrome':'WebView2',await evaluate('navigator.userAgent'),await evaluate('[innerWidth,innerHeight]'))
  async function command(command, opts={}) {
    const body=JSON.stringify(JSON.stringify({command,...opts}))
    const r=await evaluate('(async()=>{const r=await fetch("/command",{method:"POST",headers:{"Content-Type":"application/json"},body:'+body+'}); return [r.status,await r.json()]})()')
    assert.equal(r?.[0],200,command+' '+JSON.stringify(r?.[1]?.error))
    return r[1]
  }
  // AG-65 b44e97a5a47dec607960abe317da074742950cfb. Drive only this fixture's visible local shell.
  const has=text=>'document.querySelector("main").innerText.includes('+JSON.stringify(text)+')'
  const input=async (selector,value)=>{
    const q='document.querySelector('+JSON.stringify(selector)+')'
    await until('!!'+q+' && !'+q+'.disabled',selector)
    await evaluate('(()=>{const el='+q+';el.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(el,'+JSON.stringify(value)+');el.dispatchEvent(new Event("input",{bubbles:true}));})()')
    await wait(110)
  }
  const press=async name=>{
    const button='Array.from(document.querySelectorAll("main button")).find(b=>b.innerText.trim()==='+JSON.stringify(name)+' && !b.disabled)'
    await until('!!('+button+')',name)
    await evaluate('(()=>{const e='+button+';e.scrollIntoView({block:"center"});e.click()})()')
    await wait(200)
  }
  const resize=async (width,height=818)=>{
    await call('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor:1,mobile:false})
    await wait(170)
  }
  const screenshot=async name=>{
    const shot=await call('Page.captureScreenshot',{format:'jpeg',quality:78})
    for(const chunk of shot.data.match(/.{1,1800}/g)) console.log('HISTORYIMAGE'+name,chunk)
  }
  const layout=async (phase,language,theme)=>{
    const report=await evaluate('(()=>{const main=document.querySelector("main");let overflow=Array.from(main.querySelectorAll("section,div.glass,button,table,th,td,p,pre,input,summary")).filter(e=>e.getBoundingClientRect().width && (e.clientWidth+2<e.scrollWidth||e.getBoundingClientRect().right>main.getBoundingClientRect().right+2||e.getBoundingClientRect().left<main.getBoundingClientRect().left-2)).map(e=>[e.tagName,e.id,e.className,e.clientWidth,e.scrollWidth]).slice(0,6);return {width:innerWidth,doc:document.documentElement.scrollWidth,area:main.clientWidth,content:main.scrollWidth,overflow,theme:document.documentElement.dataset.theme,language:document.documentElement.lang}})()')
    assert.equal(report.theme,theme)
    assert.equal(report.language,language)
    assert(report.width>=report.doc && report.content<=report.area+2 && !report.overflow.length,phase+' '+JSON.stringify(report))
    assert(!await evaluate(has('not-authorized-076')))
  }
  await click('a[href="/history"]')
  await until('!!document.querySelector("main a[href=\'/settings\']")','locked recovery path')
  assert(!await evaluate('!!document.querySelector("#history-text")'))
  await click('main a[href="/settings"]')
  await input('main input[type="password"]',secret)
  await press("Unlock Vault")
  await until('!document.querySelector("main input[type=password]")','unlocked vault')
  console.log('PASS locked before read and unlocked in Settings')
  await resize(1340)
  await click('a[href="/telemetry"]')
  await until(has("Encrypted performance history"),'telemetry session controls')
  const plotted='document.querySelector("#ws-telem-cpu")?.closest("svg")?.querySelector("polyline")?.points?.length || 0'
  assert.equal(await evaluate(plotted),0)
  assert(!await evaluate(has('Healthy')))
  await click('main a[href="/plugins"]')
  const tile='Array.from(document.querySelectorAll(".ws-plugin-tile")).find(e=>e.innerText.includes("StrataPulse"))'
  await until('!!('+tile+')','Pulse tile in market')
  await evaluate('('+tile+').click()')
  await click('main [role="checkbox"][aria-label="StrataPulse"]')
  await until('!!document.querySelector("main [aria-label=StrataPulse][data-state=checked]")','Pulse is selected')
  await click('a[href="/telemetry"]')
  await click('main a[href="/service"]')
  await press('Live')
  await click('a[href="/telemetry"]')
  await until(has('Save for this session'),'opt-in to encrypted Pulse')
  assert.equal((await command('pulse-query')).history,'live_only')
  await press('Refresh')
  await until('('+plotted+')>=2','two measured display updates')
  assert(await evaluate(plotted)<=24)
  await evaluate('(()=>{const old=window.fetch;window.restoreQuery=()=>{window.fetch=old};window.fetch=(url,args)=>url==="/command" && args?.body && JSON.parse(args.body).command==="pulse-query" ? Promise.reject(new Error("unavailable")) : old(url,args)})()')
  await press('Refresh')
  await until(has('Query failed'),'read failure without stale chart')
  assert.equal(await evaluate(plotted),0)
  await evaluate('window.restoreQuery()')
  await press('Refresh')
  await until('!('+has('Query failed')+')','read restored')
  await press('Refresh')
  await until('('+plotted+')>=2','chart restored')
  console.log('PASS real readings / blank while idle or failed / chart recovery')
  await press('Save for this session')
  await until(has('On for this session'),'archive active')
  await until(has('measurements · Commit'),'saved receipt')
  const state=await command('pulse-query')
  assert(state.archive.active && !state.archive.failed && state.archive.points>0)
  console.log('PASS Settings unlock → plugin market → Pulse opt-in → service live → per-session encrypted recording',state.archive)
  await screenshot('SAVE')
  await click('main a[href="/history/pulse"]')
  await until('!!document.querySelector("#history-series")','direct telemetry link to saved metrics')
  await press('Search')
  await until(has('pulse.memory.used.bytes'),'first real stored values')
  const readRows=()=>evaluate('Array.from(document.querySelectorAll("main tbody tr")).map(t=>t.innerText)')
  const initial=await readRows()
  assert(initial.length>0)
  console.log('PASS saved measured bytes, initial points',initial.length)
  await wait(5200)
  assert.deepEqual(await readRows(),initial)
  await press('Refresh results')
  await until('document.querySelectorAll("main tbody tr").length===24','refreshed page of 24')
  assert.notDeepEqual(await readRows(),initial)
  await click('main a[href="/telemetry"]')
  await press('Stop saving')
  await until(has('Save for this session'),'explicit return to live only')
  const stopped=await command('pulse-query')
  assert(!stopped.archive.active && stopped.history==='live_only' && stopped.archive.frames>24)
  await click('a[href="/service"]')
  await press('Stop')
  await click('a[href="/telemetry"]')
  await until(has("Start or resume monitoring"),'stopped telemetry')
  assert.equal(await evaluate(plotted),0)
  await click('a[href="/history"]')
  await click('main a[href="/history/pulse"]')
  await press('Search')
  await until(has('pulse.memory.used.bytes'),'stored history after stopping')
  const lastTimes=await evaluate('Array.from(document.querySelectorAll("main tbody tr")).map(r=>r.querySelector("td .text-xs").innerText)')
  assert.equal(lastTimes.length,24)
  assert(lastTimes.every(t=>/^\d{18,19} ns$/.test(t)))
  console.log('PASS active snapshot stable, refresh, stop saving and stop monitoring',stopped.archive)
  for(const language of ['en','zh-CN']){
    const zh=language==='zh-CN'
    await command('set-language',{language})
    const [search,next,prev,first,last,clear]=zh?['检索','下一页','上一页','首页','末页','清空']:['Search','Next','Previous','First','Last','Clear']
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(780)
      await resize(1340)
      await click('a[href="/history"]')
      await click('main a[href="/history/pulse"]')
      await press(search)
      await until(has('pulse.memory.used.bytes'),'read from normal history navigation')
      await until(has(zh?'本页峰值':'Page peak'),'page peak')
      const committed=await readRows()
      assert.equal(committed.length,24)
      assert(committed.every((t,i)=>t.includes(lastTimes[i]) && t.includes(' MB')))
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]){
        await resize(width)
        await layout('performance readings',language,theme)
        const times=await evaluate('Array.from(document.querySelectorAll("main tbody tr td:first-child p.ws-num span")).map(t=>{const r=document.createRange();r.selectNodeContents(t);return [t.textContent,r.getClientRects().length]})')
        assert.equal(times.length,24)
        assert(times.every(([t,n])=>n===1 && /^\d\d:\d\d:\d\d\.\d{9}$/.test(t)),JSON.stringify([width,times.slice(0,2)]))
        if (zh && theme==='white-acrylic' && width===480) await screenshot('SERIES480')
        if (zh && theme==='white-acrylic' && width===640) await screenshot('SERIES640')
        if (!zh && theme==='liquid-glass' && width===1340) await screenshot('SERIES')
      }
      await resize(1024)
      await press(prev)
      assert.notDeepEqual(await readRows(),committed)
      await press(next)
      assert.deepEqual(await readRows(),committed)
      await press(first)
      assert.notDeepEqual(await readRows(),committed)
      await press(last)
      assert.deepEqual(await readRows(),committed)
      await press(clear)
      await input('#history-through','2000-01-01T00:00')
      await press(search)
      await until(has(zh?'此时段没有保存':'No saved measurements'),'empty interval')
      await press(clear)
      await input('#history-from','2001-01-01T00:00')
      await input('#history-through','2000-01-01T00:00')
      await press(search)
      await until(has(zh?'请选择有效':'Choose valid'),'time validation')
      await press(clear)
      await evaluate('document.querySelector("#history-series").focus()')
      for(const key of ['Enter','Home','Enter']){
        await call('Input.dispatchKeyEvent',{type:'keyDown',key,code:key,windowsVirtualKeyCode:key==='Enter'?13:36})
        await wait(130)
        await call('Input.dispatchKeyEvent',{type:'keyUp',key,code:key,windowsVirtualKeyCode:key==='Enter'?13:36})
      }
      await until(has(zh?'CPU 使用率':'CPU usage'),'keyboard metric selection')
      await press(search)
      await until(has('pulse.cpu.usage.ppm'),'CPU series')
      assert((await readRows()).some(t=>t.includes(' ppm')))
      await click('main a[href="/history"]')
      await until('!!document.querySelector("#history-text")','object history')
      await input('#history-kind','application')
      await press(search)
      await until(has('Aurora Studio'),'object search remains available')
      console.log('PASS',language,theme,'telemetry series / filtering / keyboard / exact pages / objects / 14 widths')
    }
  }
  await click('a[href="/settings"]')
  await press('立即锁定')
  await until('!!document.querySelector("main input[type=password]")','locked')
  await click('a[href="/history"]')
  await click('main a[href="/history/pulse"]')
  assert(!await evaluate('!!document.querySelector("#history-series")'))
  assert(!await evaluate(has('pulse.memory.used.bytes')))
  const fs=await import('node:fs')
  const path=await import('node:path')
  const dir=path.join(process.env.RUNNER_TEMP,'saved-history')
  const pulse=fs.readdirSync(dir).map(name=>path.join(dir,name,'plugins','state','strata.pulse')).find(p=>fs.existsSync(p))
  assert(pulse && fs.existsSync(path.join(pulse,'released')))
  assert(!fs.readdirSync(pulse).some(s=>/^(?:history|latest|peaks|samples)/.test(s)))
  console.log('PASS lock clears measurements, no private plaintext histories')
  console.log('Console exception or warning events',JSON.stringify(errors))
  assert.equal(errors.length,0)
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
