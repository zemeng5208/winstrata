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
  // AG-65 7eaab02877a75aa336bbf3d231f5e9f592425415. Drive only this fixture's visible local shell.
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
  const ids=['strata.process','strata.apps']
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
  await click('a[href="/plugins"]')
  await choose(ids[0])
  const first=await choose(ids[1])
  assert.equal(await evaluate('document.querySelector('+JSON.stringify(first)+').disabled'),true)
  const scopeLink='Array.from(document.querySelectorAll("main a")).find(e=>e.pathname==="/settings" && e.innerText.includes("Watch processes"))'
  await until('!!('+scopeLink+')','open scope from Apps')
  await evaluate('('+scopeLink+').click()')
  const ink='Array.from(document.querySelectorAll("main div")).map(e=>e.shadowRoot?.querySelector(".ink")).find(e=>e?.getAttribute("aria-label")?.includes("Watch processes"))'
  await until('!!('+ink+')','process switch in Settings')
  assert.equal(await evaluate('('+ink+').getAttribute("aria-checked")'),'false')
  await evaluate('(()=>{const e=('+ink+'); e.scrollIntoView({block:"center"});e.click()})()')
  await until('('+ink+').getAttribute("aria-checked")==="true"','consented')
  await press('Save Scope')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.onboarding.scope.watchProcesses)','saved choice')
  await click('a[href="/plugins"]')
  for(const id of ids) await select(id)
  await click('a[href="/service"]')
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.phase==="running").length===2)','both live')
  const before=pids(await state())
  assert(before.every(p=>p>0))
  const openMarket=async id=>{
    await click('a[href="/plugins"]')
    await choose(id)
    await click('#plugin-details a[href="/activity/shared"]')
  }
  const openHome=async ()=>{
    await click('a[href="/activity"]')
    await click('main a[href="/activity/shared"]')
  }
  await openMarket(ids[1])
  await press('View running apps')
  await until(has('No matching apps to show'),'real empty result')
  console.log('PASS disabled until scope, empty result')
  await press('Clear results')
  assert(!await evaluate(has('No matching apps to show')))
  execFileSync('rustc',['--crate-name','view_probe','plugins/strata-apps/tests/support/sample_app.rs','-o',program],{stdio:'inherit'})
  fs.copyFileSync(program,outside)
  const denied=await start(outside)
  const expected=[]
  for(let i=0;i<4;i++)expected.push(await start(program))
  expected.sort((a,b)=>a-b)
  const rows='Array.from(document.querySelectorAll("main tbody tr"),r=>Number(r.cells[0].innerText)).sort((a,b)=>a-b)'
  const verify=async ()=>{
    await until(rows+'.length===4','four real processes')
    const list=await evaluate(rows)
    assert.deepEqual(list,expected)
    assert(!list.includes(denied))
    assert.equal(await evaluate('document.querySelectorAll("main table").length'),1)
    assert(await evaluate(has('view-probe')))
    const seq=await evaluate('document.querySelector("main [role=status]")?.innerText.match(/#([0-9]+)/)?.[1]')
    assert(Number(seq)>0)
    return Number(seq)
  }
  let n=0, grouped=0
  async function simultaneous(zh) {
    const command = JSON.stringify(JSON.stringify({command:"shared-activity",sourcePid:before[0],appsPid:before[1]}))
    const button='Array.from(document.querySelectorAll("main button")).find(b=>b.innerText.trim()==='+JSON.stringify(zh?'重新取样':'Take another sample')+' && !b.disabled)'
    await until('!!('+button+')','visible read action before concurrent requests')
    const others = await evaluate('(async()=>{ const b='+button+'; b.click(); return await Promise.all(Array.from({length:5},async()=>{const res=await fetch("/command",{method:"POST",headers:{"Content-Type":"application/json"},body:'+command+'}); const row=await res.json(); return [res.status,row.sequence,row.requests,row.programs?.flatMap(p=>p.processes.map(x=>x.pid)).sort((a,b)=>a-b)]}))})()')
    assert.equal(others?.length,5)
    const visible=await verify()
    const all = [String(visible),...others.map(x=>x[1])]
    for(const [status,seq,requests,ids] of others) {
      assert.equal(status,200)
      assert.deepEqual(ids,expected)
      assert.equal(all.filter(x=>x===seq).length,requests)
    }
    const count = all.filter(x=>x===String(visible)).length
    if (count>1) grouped++
    const label=zh?('本次采样供 '+count+' 个请求使用'):count===1?'1 request':('Shared by '+count+' requests')
    assert.equal(await evaluate(has(label)),true,label)
    console.log("PASS CONCURRENT",zh?"zh-CN":"en","requests",all.length,"samples",new Set(all).size,"visible",count)
    return visible
  }
  for(const language of ['en','zh-CN']){
    await command('set-language',{language})
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      const zh=language!=='en'
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(780)
      await resize(1340)
      if(n%3===0)await openHome()
      else await openMarket(ids[n%2])
      await press(zh?'查看运行软件':'View running apps')
      const first=await verify()
      await wait(1100)
      assert.equal(await verify(),first)
      assert.equal(await evaluate(has(zh?'本次采样供 1 个请求使用':'1 request')),true)
      const second=await simultaneous(zh)
      assert(second>first)
      assert.deepEqual(pids(await state()),before)
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]){
        await resize(width)
        await layout('result',language,theme)
        if((width===1340&&n===0)||(width===480&&n===4)||(width===1590&&n===2))await screenshot('view'+width)
      }
      await resize(1340)
      const toggle=zh?'button[aria-label="折叠侧边栏"]':'button[aria-label="Toggle sidebar"]'
      await click(toggle)
      await layout('collapsed',language,theme)
      await click(toggle)
      assert.equal(await verify(),second)
      await press(zh?'清除结果':'Clear results')
      await until(rows+'.length===0','cleared')
      assert(!await evaluate(has('view-probe')))
      console.log('PASS SHARED',language,theme,first,second,'one file, four PIDs, excluded sibling, 14 widths, sidebar states, both providers unchanged')
      n++
    }
  }
  await command('set-language',{language:'en'})
  await call('Page.reload',{})
  await wait(780)
  await openMarket(ids[0])
  await press('View running apps')
  await verify()
  await command('pause-sampler',{plugin:ids[0],pid:before[0]})
  await until(has('Collection is paused'),'revoked visible view on pause')
  assert(!await evaluate(has('view-probe')))
  await click('a[href="/plugins"]')
  await choose(ids[0])
  await press('Resume this plugin')
  await openMarket(ids[1])
  await press('View running apps')
  await verify()
  const countLabel=async text=>assert.equal(await evaluate('Array.from(document.querySelectorAll("main [role=status] span"),e=>e.innerText).includes('+JSON.stringify(text)+')'),true,text)
  await countLabel('1 program file')
  await countLabel('4 processes')
  const finish=async child=>{
    const complete=once(child,'exit')
    child.stdin.end()
    assert.equal((await complete)[0],0)
  }
  await Promise.all(children.slice(2).map(finish))
  await press('Take another sample')
  await until(rows+'.length===1','one process left')
  assert.deepEqual(await evaluate(rows),[children[1].pid])
  await countLabel('1 program file')
  await countLabel('1 process')
  await finish(children[1])
  await press('Take another sample')
  await until(has('No matching apps to show'),'empty after all matching processes exit')
  await countLabel('0 program files')
  await countLabel('0 processes')
  assert.equal(await evaluate(rows+'.length'),0)
  assert(!await evaluate(has('view-probe')))
  console.log('PASS actual 4, 1 and 0 processes, singular and plural numbers, no stale rows')
  const again=await start(program)
  await press('Take another sample')
  await until(rows+'.length===1','one new process')
  assert.deepEqual(await evaluate(rows),[again])
  await command('set-scope',{roots:[path.join(process.env.RUNNER_TEMP,"view-scope")],watchProcesses:false})
  await until(has('Choose the program folder'),'revoked visible view on scope change')
  assert(!await evaluate(has('view-probe')))
  assert.deepEqual(pids(await state()),[null,null])
  console.log('PASS revoked on pause, resumed from GUI, revoked scope clears both PIDs and visible result')
  await click('a[href="/service"]')
  await press('Stop')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.run==="stopped")','global stop')
  console.log('Console exception or warning events',JSON.stringify(errors))
  assert(grouped>0, 'at least one desktop read must share the next sample')
  assert.equal(errors.length,0)
} finally {
  for(const proc of children)proc.stdin.end()
  socket?.close()
  browser?.kill()
  app.kill()
}
