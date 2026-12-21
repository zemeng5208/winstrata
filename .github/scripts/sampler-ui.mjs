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
  // AG-65 914247bb8afdc1077c5e293bba1d3691fa63dcc3. Drive only this fixture's visible local shell.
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
  const ids=['strata.process','strata.services','strata.startup']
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
  const first=await choose(ids[0])
  assert.equal(await evaluate('document.querySelector('+JSON.stringify(first)+').disabled'),true)
  const scopeLink='Array.from(document.querySelectorAll("main a")).find(e=>e.pathname==="/settings" && e.innerText.includes("Watch processes"))'
  await until('!!('+scopeLink+')','open scope from Process')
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
  await click('main a[href="/service"]')
  await press('Live')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.phase==="running").length===3)','all three live')
  const before=pids(await state())
  assert(before.every(p=>p>0))
  console.log('PASS scope refusal and recovery from Settings, three real processes',before)
  const out='document.querySelector("main output")'
  const query='Number('+out+'?.innerText)'
  const arm=async()=>until(query+'>0','real samples')
  let n=0
  for(const language of ['en','zh-CN']){
    await command('set-language',{language})
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      const zh=language!=='en'
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(780)
      await resize(1340)
      await click('a[href="/plugins"]')
      for(const id of ids.filter(id=>id!==ids[n%3])){
        await choose(id)
        await arm()
        await press(zh?'暂停此插件':'Pause this plugin')
        await until(has(zh?'恢复此插件':'Resume this plugin'),'resume available')
        await arm()
        const pausedCount=await evaluate(query)
        await wait(450)
        const stopped=await command('sampler-status',{plugin:id,pid:report(await state(),id).pid})
        assert.equal(stopped.phase,'paused')
        assert.equal(Number(stopped.samples),pausedCount)
        await press(zh?'恢复此插件':'Resume this plugin')
        await until(query+'>'+pausedCount,'individual resume')
        assert.deepEqual(pids(await state()),before)
      }
      const target=ids[n%3]
      await choose(target)
      await arm()
      assert.deepEqual(pids(await state()),before)
      await press(zh?'暂停此插件':'Pause this plugin')
      await until(has(zh?'恢复此插件':'Resume this plugin'),'resume available')
      await arm()
      const count=await evaluate(query)
      const now=await state()
      assert.deepEqual(pids(now),before)
      for(const id of ids)assert.equal(report(now,id).phase,target===id?'paused':'running')
      const check=async()=>{
        await layout('Sampler',language,theme)
        const geometry=await evaluate('(()=>{const tiles=Array.from(document.querySelectorAll(".ws-plugin-tile"));const alerts=Array.from(document.querySelectorAll("main [data-slot=alert]")).filter(a=>a.querySelector("[data-slot=alert-title]"));return {tiles:tiles.length,icons:tiles.filter(t=>{const icon=t.querySelector(":scope>svg");return !!icon&&icon.getBoundingClientRect().width>=12&&icon.getBoundingClientRect().height>=12}).length,alerts:alerts.map(a=>{const icon=a.querySelector(":scope>svg")?.getBoundingClientRect(),title=a.querySelector("[data-slot=alert-title]"),text=document.createRange();text.selectNodeContents(title);return [title.textContent,!!icon,icon?.right,text.getBoundingClientRect().left,title.clientWidth,title.scrollWidth]})}})()')
        assert.equal(geometry.tiles,24)
        assert.equal(geometry.icons,24)
        assert(geometry.alerts.length>0 && geometry.alerts.every(([title,icon,edge,left,width,content])=>icon && edge+2<=left && width+1>=content),JSON.stringify(geometry))
        const action=await evaluate('(()=>{const count='+out+', button=count?.parentElement?.parentElement?.querySelector("button");if(!button)return [];const x=count.getBoundingClientRect(),y=button.getBoundingClientRect();return [button.offsetWidth,button.clientWidth,button.scrollWidth, x.bottom<=y.top||x.right<=y.left||x.left>=y.right||x.top>=y.bottom]})()')
        assert(action[0]>0 && action[1]+2>=action[2] && action[3],JSON.stringify(action))
      }
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]){
        await resize(width)
        await check()
        if((width===1340 && n===0)||(width===480 && n===4)||(width===1590 && n===2)){
          await evaluate(out+'.scrollIntoView({block:"center"})')
          await wait(130)
          await screenshot('pause'+width)
        }
      }
      await resize(1340)
      const toggle=zh?'button[aria-label="折叠侧边栏"]':'button[aria-label="Toggle sidebar"]'
      await click(toggle)
      assert(await evaluate('!!document.querySelector(".ws-app.collapsed")'))
      await check()
      await click(toggle)
      assert(!(await evaluate('!!document.querySelector(".ws-app.collapsed")')))
      assert.equal(await evaluate(query),count)
      const live=await command('sampler-status',{plugin:target,pid:report(now,target).pid})
      assert.equal(Number(live.samples),count)
      await press(zh?'恢复此插件':'Resume this plugin')
      await until(query+'>'+count,'sampling resumed')
      assert.deepEqual(pids(await state()),before)
      assert.equal(report(await state(),target).phase,'running')
      console.log('PASS SAMPLER',language,theme,target,count,'3 paused and resumed, 14 widths, 24 SVG icons, title, focus, sidebar states, same PIDs')
      n++
    }
  }
  await command('set-language',{language:'en'})
  await call('Page.reload',{})
  await wait(780)
  await click('a[href="/service"]')
  await press('Pause')
  const running='fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.phase==="running").length)'
  await until(running+'.then(n=>n===0)','all released on global pause')
  await press('Resume')
  await until(running+'.then(n=>n===3)','all resumed')
  await click('a[href="/plugins"]')
  for(const id of ids) await select(id,false)
  await until(running+'.then(n=>n===0)','all disabled')
  await click('a[href="/service"]')
  await press('Stop')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.run==="stopped")','global stop')
  console.log('PASS global pause / resume, individual disable, global stop')
  console.log('Console exception or warning events',JSON.stringify(errors))
  assert.equal(errors.length,0)
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
