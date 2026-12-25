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
    console.log('Visible frame numbers',await evaluate('Array.from(document.querySelectorAll("main .ws-bento-sub, main .ws-num")).filter(e=>e.innerText.includes("#")).map(e=>e.innerText.slice(0,100))'))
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
  // AG-65 233d98b602073caa1634fc4d18456d9bac1750c5. Drive only this fixture's visible local shell.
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
    const report=await evaluate('(()=>{const main=document.querySelector("main");let overflow=Array.from(main.querySelectorAll("section,div.glass,dl,dd,dt,button,table,th,td,p,pre,input,summary")).filter(e=>e.getBoundingClientRect().width && (e.clientWidth+2<e.scrollWidth||e.getBoundingClientRect().right>main.getBoundingClientRect().right+2||e.getBoundingClientRect().left<main.getBoundingClientRect().left-2)).map(e=>[e.tagName,e.id,e.className,e.clientWidth,e.scrollWidth,e.innerText.slice(0,42)]).slice(0,6);return {width:innerWidth,doc:document.documentElement.scrollWidth,area:main.clientWidth,content:main.scrollWidth,overflow,theme:document.documentElement.dataset.theme,language:document.documentElement.lang}})()')
    assert.equal(report.theme,theme)
    assert.equal(report.language,language)
    assert(report.width>=report.doc && report.content<=report.area+2 && !report.overflow.length,phase+' '+JSON.stringify(report))
  }
  const ids=['strata.pulse','strata.health','strata.budget']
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
  const dashboard='a[href="/"]'
  const performancePage='a[href="/telemetry"]'
  const service='a[href="/service"]'
  const plugins='a[href="/plugins"]'
  const sample='(document.querySelector("main")?.innerText.match(/(?:Sample|采样) #([0-9]+) · /)?.[1] || "")'
  const bento='(document.querySelector("main")?.innerText.match(/Pulse (?:sample|采样) #([0-9]+)/)?.[1] || "")'
  const readings='Array.from(document.querySelectorAll("main dl")).find(e=>/Host RSS|宿主驻留内存/.test(e.innerText))'
  const checked='(document.querySelector("main")?.innerText.match(/Pulse (?:sample|采样) #([0-9]+) · /)?.[1] || "")'
  const show=async(zh=false)=>{
    await press(zh?'预览资源用量':'Preview resource usage')
    await until('!!('+readings+') && Number('+checked+')>0','resource preview')
    const rows=await evaluate('Array.from(('+readings+').querySelectorAll("dd"), e=>e.innerText)')
    assert.equal(rows.length,6)
    assert.equal(rows[0].split(' / ').reduce((a,v)=>a+Number(v),0),8)
    assert(rows[1].includes('%')&&rows[2].includes(' / ')&&rows[3].includes(' / '),JSON.stringify(rows))
    assert(rows[4].split(' / ').length===3 && rows[5].length>0)
    assert(await evaluate(has(zh?'诊断时间':'Checked')))
    return Number(await evaluate(checked))
  }
  const empty=async()=>{
    assert(!await evaluate('!!('+readings+')'))
    assert(!await evaluate(checked))
  }
  const openPreview=async()=>{
    await click(performancePage)
    await until('Number('+sample+')>0','Pulse reporting')
    await empty()
    await show()
  }
  await click(performancePage)
  assert(!await evaluate(sample))
  await until(has('Enable StrataPulse, StrataHealth and StrataBudget'),'preconditions')
  await click('main a[href="/plugins"]')
  for (const id of ids) await select(id)
  await click(performancePage)
  await until(has('Start or resume live monitoring.'),'launch guidance')
  await click('main a[href="/service"]')
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.phase==="running").length===3)','Pulse and two independent diagnostics')
  const before=pids(await state())
  assert(before.every(p=>p>0))
  await click(dashboard)
  await until('!!'+bento,'dashboard frame')
  const initial=Number(await evaluate(bento))
  await click(performancePage)
  await until('Number('+sample+')>='+initial,'same or later live frame')
  const grouped=new Map()
  for(let n=0;n<24;n++){
    const data=await command('pulse-query')
    assert(data.ok && data.sourcePid===before[0])
    assert(data.sample && /^\d+$/.test(data.sample.sequence) && /^\d{16,19}$/.test(data.sample.sampledNs))
    assert(data.readings.length>0 && data.readings.length<=8 && !('processes' in data))
    assert(data.readings.some(r=>r.id==='memory.total.bytes' && r.value>0))
    for(const r of data.readings){
      if(r.status==='cached')assert(r.id.includes('temperature') && Number.isInteger(r.observedAtMs))
    }
    if(grouped.has(data.sample.sequence)){
      const old=grouped.get(data.sample.sequence)
      assert.deepEqual(data.sample,old.sample)
      assert.deepEqual(data.readings,old.readings)
    }
    grouped.set(data.sample.sequence,data)
  }
  assert(grouped.size<24)
  console.log('PASS PULSE actual repeated reads',24,'distinct samples',grouped.size)
  let n=0
  for(const language of ['en','zh-CN']){
    await command('set-language',{language})
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      const zh=language!=='en'
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(780)
      await resize(1340)
      await click(dashboard)
      await until('!!'+bento,'Pulse dashboard after reload')
      const first=Number(await evaluate(bento))
      await click(performancePage)
      await until('Number('+sample+')>='+first,'live telemetry')
      await wait(850)
      await press(zh?'刷新':'Refresh')
      await until('Number('+sample+')>'+first,'later sample')
      await until(has(zh?'重复刷新不加点':'Refreshing the same sample'),'identified trend')
      assert(await evaluate('!!document.querySelector("main svg #ws-telem-cpu")'),'trend available')
      await press(zh?'查询健康诊断快照':'Query Health Counters')
      await press(zh?'按现有预算评估':'Evaluate current budget')
      await until('document.querySelectorAll("main table").length>=3','independent Health and Budget results')
      assert.deepEqual(pids(await state()),before)
      const start=await show(zh)
      assert(start>=first)
      await wait(850)
      const next=await show(zh)
      assert(next>=start)
      await evaluate('('+readings+').closest("[data-kind]").scrollIntoView({block:"start"})')
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]){
        await resize(width)
        await layout('telemetry',language,theme)
        if((width===1340&&n===0)||(width===480&&n===4)||(width===1590&&n===2))await screenshot('resource'+width)
      }
      await resize(1340)
      const toggle=zh?'button[aria-label="折叠侧边栏"]':'button[aria-label="Toggle sidebar"]'
      await click(toggle)
      await layout('collapsed',language,theme)
      await click(toggle)
      await press(zh?'清除预览':'Clear preview')
      await empty()
      console.log('PASS PREVIEW',language,theme,start,next,'six metrics, two times, clear, fourteen widths and both sidebars')
      const latest=Number(await evaluate(sample))
      assert(latest>first)
      await click(dashboard)
      await until('Number('+bento+')>='+latest,'return to dashboard')
      console.log('PASS PULSE views',language,theme,first,latest,'14 widths, both sidebar states, diagnostics and budget')
      n++
    }
  }
  await command('set-language',{language:'en'})
  await call('Page.reload',{})
  await wait(780)
  await openPreview()
  await click(service)
  await press('Pause')
  await click(performancePage)
  assert(!await evaluate(sample))
  await empty()
  await until(has('Start or resume live monitoring.'),'pause explanation')
  assert.equal((await command('pulse-query')).status,'idle')
  await click(service)
  await press('Resume')
  await click(performancePage)
  await until('!!'+sample,'resume live measurements')
  await show()
  await click(plugins)
  await select(ids[0],false)
  await click(performancePage)
  assert(!await evaluate(sample))
  await empty()
  await until(has('Enable StrataPulse, StrataHealth and StrataBudget'),'withdrawal')
  const denied=await command('pulse-query')
  assert.equal(denied.status,'idle')
  assert(!denied.sample && !denied.readings)
  console.log('PASS pause, resume and deselect clear visible Pulse frames')
  await click(service)
  await press('Stop')
  assert.equal(errors.length,0,JSON.stringify(errors))
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
