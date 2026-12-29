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
const children=[]
const fs=await import("node:fs")
const path=await import("node:path")
const file=linux?"view-probe":"view-probe.exe"
const program=path.join(process.env.RUNNER_TEMP,"view-scope",file)
const outside=path.join(process.env.RUNNER_TEMP,file)
const start=async file=>{
  const process=spawn(file,[],{stdio:["pipe","pipe","inherit"]})
  children.push(process)
  const [pid]=await once(createInterface({input:process.stdout}),'line')
  assert.equal(Number(pid),process.pid)
  return process.pid
}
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
  // AG-65 5245aa303c5aa96fcdf1b43f91502caf20ef7f4f. Drive only this fixture's visible local shell.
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
  await resize(1340)
  const state=async()=>await evaluate('fetch("/state").then(r=>r.json())')
  const layout=async (phase,language,theme)=>{
    const report=await evaluate('(()=>{const main=document.querySelector("main");let overflow=Array.from(main.querySelectorAll("section,div.glass,button,table,th,td,p,pre,input,summary")).filter(e=>e.getBoundingClientRect().width && (e.clientWidth+2<e.scrollWidth||e.getBoundingClientRect().right>main.getBoundingClientRect().right+2||e.getBoundingClientRect().left<main.getBoundingClientRect().left-2)).map(e=>[e.tagName,e.id,e.className,e.clientWidth,e.scrollWidth,e.innerText.slice(0,42)]).slice(0,6);return {width:innerWidth,doc:document.documentElement.scrollWidth,area:main.clientWidth,content:main.scrollWidth,overflow,theme:document.documentElement.dataset.theme,language:document.documentElement.lang}})()')
    assert.equal(report.theme,theme)
    assert.equal(report.language,language)
    assert(report.width>=report.doc && report.content<=report.area+2 && !report.overflow.length,phase+' '+JSON.stringify(report))
  }
  const ids=['strata.process','strata.dependency','strata.apps']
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
  const openMarket=async id=>{
    await click('a[href="/plugins"]')
    await choose(id)
    await click('#plugin-details a[href="/activity/dependencies"]')
  }
  execFileSync('rustc',['--crate-name','view_probe','plugins/strata-apps/tests/support/sample_app.rs','-o',program],{stdio:'inherit'})
  fs.copyFileSync(program,outside)
  const denied=await start(outside)
  const expected=[]
  for(let i=0;i<4;i++)expected.push(await start(program))
  expected.sort((a,b)=>a-b)
  const rows='Array.from(document.querySelectorAll("main tbody tr"))'
  const checks='Array.from(document.querySelectorAll(\'main [role="checkbox"][aria-label]\')).filter(e=>e.getAttribute("aria-label").includes("view-probe"))'
  const pick=async (zh=false,count=2)=>{
    await press(zh?'查看占用和进程号':'Show sizes and PIDs')
    await until(checks+'.length==='+count,'in-scope executable files')
    await until(has('File size')+' && '+has('Size on disk')+' && '+has('Shared by 2 requests'),'private sizes')
    const label=await evaluate(checks+'[0].closest("label").innerText')
    const seen=label.split('PID ')[1].split(', ').map(Number).sort((a,b)=>a-b)
    assert.deepEqual(seen,expected)
    assert(!seen.includes(denied))
    const selected=await evaluate(checks+'.map(e=>e.getAttribute("aria-label").includes("view-scope"))')
    assert.equal(selected.length,count)
    assert(selected.every(Boolean))
    for(let i=0;i<count;i++){
      await evaluate(checks+'['+i+'].click()')
      await wait(110)
    }
    assert.equal(await evaluate(checks+'.every(e=>e.getAttribute("aria-checked")==="true")'),true)
    await press(zh?'检查依赖':'Check dependencies')
    await until(rows+'.length>0','first observed library')
  }
  const verify=async (zh=false)=>{
    await until(rows+'.length>0','libraries visible')
    assert(await evaluate(has('view-probe')))
    for(const pid of expected)assert(await evaluate(has('PID '+pid)))
    assert(!await evaluate(has('PID '+denied)))
    assert.equal(await evaluate('document.querySelectorAll("main table").length'),1)
    const sample=zh?'进程样本 #':'Process sample #'
    const seq=await evaluate('document.querySelector("main").innerText.split('+JSON.stringify(sample)+')[1]?.match(/^[0-9]+/)?.[0]')
    assert(Number(seq)>0)
    return Number(seq)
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
  await until('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.phase==="running").length===3)','three live')
  const before=pids(await state())
  assert(before.every(p=>p>0))
  assert.equal((await state()).dashboard.refreshMs,0)
  await openMarket(ids[1])
  await pick(false,1)
  await verify()
  await wait(9700)
  const locked=await state()
  console.log('AUTOLOCK',locked.protection.locked,locked.run,locked.paused,await evaluate(rows+'.length'))
  assert(locked.protection.locked)
  assert.deepEqual(pids(locked),[null,null,null])
  assert.equal(await evaluate(rows+'.length'),0)
  assert(!await evaluate(has('view-probe')))
  assert(await evaluate(has('Unlock the vault')))
  console.log('PASS autolock clears results and stops three providers while dashboard refresh is off')
  await unlock()
  await openMarket(ids[1])
  await until(has('To reconnect enabled plugins'),'recover view instructions after unlock')
  await click('main a[href="/service"]')
  if((await state()).run==='live'){
    if(!(await state()).paused)await press('Pause')
    await press('Resume')
  }else await press('Live')
  await openMarket(ids[0])
  await pick(false,1)
  await verify()
  for (const round of ['relock','restart']) {
  const now=pids(await state())
  assert(now.every((p,i)=>p>0&&p!==before[i]))
  console.log('PASS restored after unlock through Settings and Service')
  const part=process.env.TEST_PROVIDER
  assert(['dependency','process','apps'].includes(part))
  const gone=ids.indexOf('strata.'+part)
  const healthy=[0,1,2].filter(i=>i!==gone)
  const began=performance.now()
  const pid=now[gone]
  const expectedFile=path.resolve('target/debug/winstrata-strata-'+part+(linux?'':'.exe'))
  if(linux){
    assert.equal(fs.realpathSync('/proc/'+pid+'/exe'),fs.realpathSync(expectedFile))
    process.kill(pid,'SIGKILL')
  }else{
    const env={...process.env,WS_THIS_APP:expectedFile,WS_THIS_PID:String(pid)}
    execFileSync('pwsh',['-NoProfile','-NonInteractive','-Command','$ErrorActionPreference="Stop"; $app=Get-Process -Id ([int]$env:WS_THIS_PID); if($app.Path -ne $env:WS_THIS_APP) { throw "wrong fixture" }; Stop-Process -InputObject $app -ErrorAction Stop'],{env,stdio:'inherit'})
  }
  const afterStop=performance.now()
  await wait(2350)
  const exited=await state()
  const traceState=(label,s)=>console.log('APPS_LOCK',label,Math.round(afterStop-began),Math.round(performance.now()-began),s.protection.locked,s.run,s.paused,ids.map(id=>report(s,id).phase).join(','),JSON.stringify(pids(s).map((p,i)=>p===now[i])))
  traceState('isolation',exited)
  console.log('EXITED',ids.map(id=>[id,report(exited,id).phase,!!report(exited,id).pid]),await evaluate(rows+'.length'))
  for(const i of healthy)assert.equal(report(exited,ids[i]).pid,now[i])
  assert.equal(report(exited,ids[gone]).pid,null)
  assert.equal(report(exited,ids[gone]).phase,'faulted')
  assert.equal(report(exited,ids[gone]).enabled,true)
  assert(!await evaluate(has('File size')))
  assert(!await evaluate(has('Size on disk')))
  if(part==='apps'){
    assert(await evaluate(has('Restart StrataApps in Plugins')))
    assert(!await evaluate(checks+'[0].closest("label").innerText.includes("PID ")'))
    await verify()
    console.log('PASS Apps exit cleared private fields and kept independent graph')
  }else{
    assert.equal(await evaluate(rows+'.length'),0)
    assert(await evaluate(has('turn the stopped plugin off and back on')))
    assert(!await evaluate(has('view-probe')))
  }
  if (round==='relock') {
  // Preserve all isolation assertions. Separately observe a second real idle lock after the same exit.
  await wait(6200)
  const relocked=await state()
  traceState('relock',relocked)
  assert.equal(relocked.protection.locked,true)
  assert.deepEqual(pids(relocked),[null,null,null])
  assert.equal(await evaluate(rows+'.length'),0)
  assert(!await evaluate(has('view-probe')))
  assert(await evaluate(has('Unlock the vault')))
  console.log('PASS second lock cleared remaining providers and private rows')
  await unlock()
  await openMarket(ids[1])
  await until(has('To reconnect enabled plugins'),'second unlock instructions')
  await click('main a[href="/service"]')
  if((await state()).run==='live'){
    if(!(await state()).paused)await press('Pause')
    await press('Resume')
  }else await press('Live')
  await openMarket(ids[0])
  await pick(false,1)
  await verify()
  const resumed=pids(await state())
  assert(resumed.every((p,i)=>p>0&&p!==now[i]))
  console.log('PASS second unlock explicitly resumed three providers')
  continue
  }
  await click('a[href="/plugins"]')
  await select(ids[gone],false)
  await select(ids[gone],true)
  if(part==='apps')await choose(ids[1])
  await click('#plugin-details a[href="/activity/dependencies"]')
  await pick(false,1)
  await verify()
  const recovered=pids(await state())
  assert(recovered[gone]>0&&recovered[gone]!==pid&&healthy.every(i=>recovered[i]===now[i]))
  console.log('PASS exited '+part+' cleared affected fields, other two providers survived reactivation')
  await click('a[href="/service"]')
  await press('Stop')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.run==="stopped")','global stop')
  console.log('Console exception or warning events',JSON.stringify(errors))
  assert.equal(errors.length,0)
  }
} finally {
  for(const proc of children)proc.stdin.end()
  socket?.close()
  browser?.kill()
  app.kill()
}
