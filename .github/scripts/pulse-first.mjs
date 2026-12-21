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
const launchedAt=Date.now()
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
  let page, endpoint=false, anyPage=false
  for(let i=0; i<60 && !page; i++) {
    await wait(500)
    assert.equal(app.exitCode, null, 'desktop stopped')
    const pages = await fetch('http://127.0.0.1:19761/json/list').then(r=>{endpoint=true;return r.json()}).catch(()=>[])
    anyPage ||= pages.some(p=>p.type==='page')
    page=pages.find(p=>p.type==='page' && p.url.startsWith('http://127.0.0.1:'))
  }
  console.log("DISCOVERY", JSON.stringify({elapsedMs:Date.now()-launchedAt,endpoint,anyPage,localPage:!!page}))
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
    console.log('Alerts',await evaluate('Array.from(document.querySelectorAll("main [role=alert]")).map(e=>[e.dataset.slot,e.classList.contains("text-destructive"),e.innerText.slice(0,140)])'))
    console.log('Monitor status', await evaluate('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.enabled||s.onboarding.optedIn.includes(p.id)).map(p=>[p.id,p.phase,p.enabled,!!p.pid]))'))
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
  // AG-65 57abd3e82305f0660b225df2da72c3f85cc1f4a4. Drive only this fixture's visible local shell.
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
    if(name!=='Resume'||process.env.EXERCISE!=='rapid')await wait(200)
  }
  const resize=async (width,height=818)=>{
    await call('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor:1,mobile:false})
    await wait(170)
  }
  const screenshot=async name=>{
    const shot=await call('Page.captureScreenshot',{format:'jpeg',quality:78})
    for(const chunk of shot.data.match(/.{1,1800}/g)) console.log('HISTORYIMAGE'+name,chunk)
  }
  await resize(1340)
  const state=async()=>await evaluate('fetch("/state").then(r=>r.json())')
  const layout=async (phase,language,theme)=>{
    const report=await evaluate('(()=>{const main=document.querySelector("main");let overflow=Array.from(main.querySelectorAll("section,div.glass,button,table,th,td,p,pre,input,summary")).filter(e=>e.getBoundingClientRect().width && (e.clientWidth+2<e.scrollWidth||e.getBoundingClientRect().right>main.getBoundingClientRect().right+2||e.getBoundingClientRect().left<main.getBoundingClientRect().left-2)).map(e=>[e.tagName,e.id,e.className,e.clientWidth,e.scrollWidth,e.innerText.slice(0,42)]).slice(0,6);return {width:innerWidth,doc:document.documentElement.scrollWidth,area:main.clientWidth,content:main.scrollWidth,overflow,theme:document.documentElement.dataset.theme,language:document.documentElement.lang}})()')
    assert.equal(report.theme,theme)
    assert.equal(report.language,language)
    assert(report.width>=report.doc && report.content<=report.area+2 && !report.overflow.length,phase+' '+JSON.stringify(report))
  }
  const ids=['strata.pulse']
  const report=(s,id)=>s.plugins.find(p=>p.id===id)
  const pids=s=>ids.map(id=>report(s,id).pid)
  const choose=async id=>{
    const name=report(await state(),id).name
    const tile='Array.from(document.querySelectorAll(".ws-plugin-tile")).find(e=>e.innerText.includes('+JSON.stringify(name)+'))'
    await until('!!('+tile+')',id+' in market')
    await evaluate('(()=>{const tile=('+tile+');tile.scrollIntoView({block:"center"});tile.click()})()')
    const box='main [role="checkbox"][aria-label="'+name+'"]'
    await until('!!document.querySelector('+JSON.stringify(box)+')',id+' checkbox')
    await until('document.activeElement?.id==="plugin-details" && document.activeElement.getBoundingClientRect().top<innerHeight && document.activeElement.getBoundingClientRect().bottom>0','selected detail focus')
    return box
  }
  const select=async (id,on=true)=>{
    const box=await choose(id)
    const q='document.querySelector('+JSON.stringify(box)+')'
    await until('!'+q+'.disabled',id+' permission')
    assert.equal(await evaluate(q+'.dataset.state'),on?'unchecked':'checked')
    await click(box)
    await until(q+'.dataset.state==="'+(on?'checked':'unchecked')+'"',id+' selected')
    const s=await state()
    assert.equal(s.onboarding.optedIn.includes(id),on)
    assert.equal(report(s,id).enabled,on)
  }
  const unlock=async()=>{
    await click('a[href="/settings"]')
    await input('main input[type="password"]',secret)
    await press('Unlock Vault')
    await until(has('Lock Vault'),'unlock confirmed')
  }
  await command('set-dashboard',{layout:{widgets:['workspace','modes','plugins-summary','storage-guard','service-telemetry'],hidden:[],density:'comfortable',refreshMs:0}})
  assert((await state()).protection.locked)
  await unlock()
  await click('a[href="/plugins"]')
  for(const id of ids) await select(id)
  await click('a[href="/service"]')
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.phase==="running").length===1)','Pulse live')
  const before=pids(await state())
  assert(before.every(p=>p>0))
  assert.equal((await state()).dashboard.refreshMs,0)
  const route=process.env.TEST_ROUTE
  const readLabel=route==="dashboard"?'Pulse sample #':'Sample #'
  const path=route==="dashboard"?'/':'/telemetry'
  await click('a[href="'+path+'"]')
  await until(has(readLabel),'live frame before lock')
  if(route==='telemetry'){
    await press('Save for this session')
    await until(has('On for this session'),'archive active')
    await wait(1750)
    await press('Refresh')
    await until(has('measurements · Commit'),'archive committed')
  }
  assert((await state()).protection.locked===false)
  await wait(9700)
  assert.equal(await evaluate(has(readLabel)),false,'clear without manual refresh')
  const locked=await state()
  assert(locked.protection.locked)
  assert.deepEqual(pids(locked),[null])
  assert(!(await evaluate(has('On for this session'))))
  const idle=await command('pulse-query')
  assert.equal(idle.status,'idle')
  assert(!idle.sample && !idle.readings && !idle.archive)
  console.log('PASS automatic lock with manual dashboard refresh',route)
  await evaluate(`(()=>{
    const orig=window.fetch
    window.testTrace=[]
    const start=performance.now()
    window.fetch=async function(...args){
      const response=await orig.apply(this,args)
      const cmd=args[0]==='/command'?JSON.parse(args[1].body).command:'state'
      if(args[0]==='/command'||args[0]==='/state'){
        response.clone().json().then(d=>{
          const p=d.plugins?.find(p=>p.id==='strata.pulse')
          window.testTrace.push([Math.round(performance.now()-start),cmd,response.status,d.run,d.paused,d.protection?.locked,p?.phase,!!p?.pid,d.status,d.ok,!!d.sourcePid,d.sample?.sequence,d.readings?.length])
        }).catch(()=>{})
      }
      return response
    }
  })()`)
  await unlock()
  await click('a[href="/service"]')
  if((await state()).run==='live'){
    if(!(await state()).paused)await press('Pause')
    await press('Resume')
  }else await press('Live')
  await click('a[href="'+path+'"]')
  try{await until(has(readLabel),'new frame after recovery')}finally{console.log('RECOVERY',JSON.stringify(await evaluate('window.testTrace')) )}
  const checks=async()=> (await evaluate('window.testTrace')).filter(row=>row[1]==="pulse-query")
  const first=await checks()
  assert(first.length>=1 && first.length<=5)
  assert(first.at(-1)[11] && first.at(-1)[12]>0)
  assert(first.slice(0,-1).every(r=>r[11]==null && r[12]===0))
  await wait(1400)
  assert.deepEqual(await checks(),first)
  assert(await evaluate(has(readLabel)))
  console.log("PASS first frame then no manual polling",route,"initial checks",first.length)
  const after=pids(await state())
  assert(after[0]>0 && before[0]!==after[0])
  const result=await command('pulse-query')
  assert.equal(result.sourcePid,after[0])
  assert(result.sample&&result.sample.sequence&&result.sample.sampledNs)
  assert(!result.archive?.active)
  assert.equal(result.history,'live_only')
  console.log('PASS independent recovery with saving off',route)
  await click('a[href="/service"]')
  await press('Stop')
  assert.equal(errors.length,0,JSON.stringify(errors))
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
