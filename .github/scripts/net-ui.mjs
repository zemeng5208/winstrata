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
  let available=0, attempts=0, entries=0
  let page
  for(let i=0; i<60 && !page; i++) {
    await wait(500)
    assert.equal(app.exitCode, null, 'desktop stopped')
    const pages = await fetch('http://127.0.0.1:19761/json/list').then(r=>r.json()).catch(()=>[])
    attempts++
    available+=pages.length?1:0
    entries+=pages.filter(p=>p.type==='page').length
    page=pages.find(p=>p.type==='page' && p.url.startsWith('http://127.0.0.1:'))
  }
  console.log('MARKET BOOT',JSON.stringify({attempts,available,entries,desktopExit:app.exitCode,browserExit:browser?.exitCode,signal:browser?.signalCode,found:!!page}))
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
  // AG-65 04717871d5fd2eaeecccb63d8488884d6d23cdeb. Drive only this fixture's visible local shell.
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
  const ids=['strata.pulse','strata.health','strata.budget','strata.filter','strata.script']
  const monitors=s=>ids.map(id=>s.plugins.find(p=>p.id===id))
  const pids=s=>monitors(s).map(p=>p.pid)
  await click('a[href="/plugins"]')
  for(const id of ids){
    const name=(await state()).plugins.find(p=>p.id===id).name
    const tile='Array.from(document.querySelectorAll(".ws-plugin-tile")).find(e=>e.innerText.includes('+JSON.stringify(name)+'))'
    await until('!!('+tile+')',id+' in the market')
    await evaluate('('+tile+').click()')
    const box='main [role="checkbox"][aria-label="'+name+'"]'
    const q='document.querySelector('+JSON.stringify(box)+')'
    await until('!!'+q+' && !'+q+'.disabled',id+' checkbox')
    await click(box)
    await until(q+'.dataset.state==="checked"',id+' selected')
    const now=await state()
    assert(now.onboarding.optedIn.includes(id),id)
    assert.equal(now.plugins.find(p=>p.id===id).enabled,true,id)
    console.log('PASS enabled via the market',id)
  }
  await click('a[href="/service"]')
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.phase==="running").length===5)','five live monitors')
  const initial=await state()
  const before=pids(initial)
  assert(before.every(p=>p>0))
  const layout=async (phase,language,theme)=>{
    const report=await evaluate('(()=>{const main=document.querySelector("main");let overflow=Array.from(main.querySelectorAll("section,div.glass,button,table,th,td,p,pre,input,summary")).filter(e=>e.getBoundingClientRect().width && (e.clientWidth+2<e.scrollWidth||e.getBoundingClientRect().right>main.getBoundingClientRect().right+2||e.getBoundingClientRect().left<main.getBoundingClientRect().left-2)).map(e=>[e.tagName,e.id,e.className,e.clientWidth,e.scrollWidth,e.innerText.slice(0,42)]).slice(0,6);return {width:innerWidth,doc:document.documentElement.scrollWidth,area:main.clientWidth,content:main.scrollWidth,overflow,theme:document.documentElement.dataset.theme,language:document.documentElement.lang}})()')
    assert.equal(report.theme,theme)
    assert.equal(report.language,language)
    assert(report.width>=report.doc && report.content<=report.area+2 && !report.overflow.length,phase+' '+JSON.stringify(report))
  }
  const {default:path}=await import('node:path')
  const checkBusy=async (checkbox,language,pid)=>{
    const current=await state()
    assert(/^[A-Za-z0-9-]+$/.test(current.user))
    const file=path.join(process.env.RUNNER_TEMP,'saved-history',current.user,'onboarding.json')
    const hold=spawn('pwsh',['-NoProfile','-NonInteractive','-Command',"$ErrorActionPreference='Stop'; $f=[System.IO.File]::Open($env:WINSTRATA_TEST_FILE,'Open','Read','ReadWrite'); try { [Console]::WriteLine('held'); [Console]::ReadLine() | Out-Null } finally { $f.Dispose() }"],{env:{...process.env,WINSTRATA_TEST_FILE:file},stdio:['pipe','pipe','inherit']})
    const done=once(hold,'close')
    try {
      const [ready]=await Promise.race([once(createInterface({input:hold.stdout}),'line'),done])
      assert.equal(ready,'held')
      await evaluate(checkbox+'.scrollIntoView({block:"center"})')
      await evaluate(checkbox+'.click()')
      const alert='document.querySelector("main [role=alert][data-slot=alert].text-destructive")'
      await until('!!'+alert+' && !'+checkbox+'.disabled','exclusive file guidance')
      const details=await evaluate('(()=>{const a='+alert+',r=a.getBoundingClientRect();return [a.innerText,r.top,r.bottom,innerHeight]})()')
      assert(details[0].includes(language==='en'?'try the switch again':'核对当前选择'),JSON.stringify(details))
      assert(details[1]>=0 && details[2]<=details[3]+1,JSON.stringify(details))
      const after=await state()
      const net=after.plugins.find(p=>p.id==='strata.net')
      assert(net.enabled && net.pid===pid && after.onboarding.optedIn.includes('strata.net'))
      assert.deepEqual(pids(after),before)
      assert.equal(await evaluate(checkbox+'.dataset.state'),'checked')
    } finally {
      hold.stdin.end('release\n')
      assert.equal((await done)[0],0)
    }
  }
  const target='main [role="checkbox"][aria-label="StrataNet"]'
  const checkbox='document.querySelector('+JSON.stringify(target)+')'
  const netTile='Array.from(document.querySelectorAll(".ws-plugin-tile")).find(e=>e.innerText.includes("StrataNet"))'
  const openNet=async()=>{
    await resize(1340)
    await click('a[href="/plugins"]')
    await until('!!('+netTile+')','StrataNet tile in market')
    await evaluate('('+netTile+').click()')
    await until('!!'+checkbox+' && !'+checkbox+'.disabled','ready to change')
  }
  let n=0
  for(const language of ['en','zh-CN']){
    await command('set-language',{language})
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(780)
      await openNet()
      assert.equal(await evaluate(checkbox+'.dataset.state'),'unchecked')
      await click(target)
      await until(checkbox+'.dataset.state==="checked"','net on')
      const now=await state()
      const net=now.plugins.find(p=>p.id==='strata.net')
      assert(net.enabled && net.phase==='running' && net.pid>0)
      assert(now.onboarding.optedIn.includes('strata.net'))
      assert.deepEqual(pids(now),before)
      assert(monitors(now).every(p=>p.phase==='running'))
      if(!linux) await checkBusy(checkbox,language,net.pid)
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]){
        await resize(width)
        await layout('Net',language,theme)
        if(!linux){
          const bounds=await evaluate('(()=>{const el=document.querySelector("main [role=alert][data-slot=alert].text-destructive"),msg=el.querySelector("[data-slot=alert-description]"),icon=el.querySelector("svg"),text=document.createRange();text.selectNodeContents(msg);const box=el.getBoundingClientRect(),edge=icon?.getBoundingClientRect()?.right??box.left;return Array.from(text.getClientRects()).every(r=>r.left>=edge+2 && r.right<=box.right && r.top>=box.top && r.bottom<=box.bottom) && msg.scrollWidth<=msg.clientWidth+1})()')
          assert(bounds,language+' '+theme+' '+width+' guidance overlaps its icon or frame')
        }
        if((width===1340 && n===0)||(width===480 && n===4)||(width===1590 && n===0)){
          await evaluate('('+(!linux?'document.querySelector("main [role=alert][data-slot=alert].text-destructive")':checkbox)+').scrollIntoView({block:"end"})')
          await wait(100)
          await screenshot("net"+width)
        }
      }
      await evaluate(checkbox+'.scrollIntoView({block:"center"})')
      await click(target)
      await until(checkbox+'.dataset.state==="unchecked"','net off')
      assert(!await evaluate('document.querySelector("main [role=alert][data-slot=alert].text-destructive")!==null'))
      const off=await state()
      assert(!off.onboarding.optedIn.includes('strata.net'))
      assert.equal(off.plugins.find(p=>p.id==='strata.net').phase,'disabled')
      assert.deepEqual(pids(off),before)
      assert(monitors(off).every(p=>p.phase==='running'))
      console.log('PASS',language,theme,'market net toggle',++n,'other five unchanged, 14 widths. Held file:',!linux)
    }
  }
  await command('set-language',{language:'en'})
  await call('Page.reload',{})
  await wait(780)
  await openNet()
  assert.equal(await evaluate(checkbox+'.dataset.state'),'unchecked')
  assert.deepEqual(pids(await state()),before)
  await click('a[href="/service"]')
  await press('Stop')
  await until('fetch("/state").then(r=>r.json()).then(s=>!s.plugins.some(p=>p.phase==="running"))','all stopped')
  console.log('PASS Live, checkbox, persisted opt-out, five other plugins, Stop')
  console.log('Console exception or warning events',JSON.stringify(errors))
  assert.equal(errors.length,0)
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
