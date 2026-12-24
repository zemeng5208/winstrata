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
  // AG-65 bbe683211aa86209b12e9a0afb976af84a35f2de. Drive only this fixture's visible local shell.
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
  const ids=['strata.process','strata.security']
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
    await click('#plugin-details a[href="/activity/security"]')
  }
  const openHome=async ()=>{
    await click('a[href="/activity"]')
    await click('main a[href="/activity/security"]')
  }
  const rows='Array.from(document.querySelectorAll("main tbody tr"))'
  const flag=async label=>{
    const el='Array.from(document.querySelectorAll("main label")).find(e=>e.innerText.includes('+JSON.stringify(label)+'))?.querySelector("[role=checkbox]")'
    await until('!!('+el+') && !('+el+').disabled',label)
    await evaluate('('+el+').click()')
    await until('('+el+').getAttribute("aria-checked")==="true"',label+' checked')
  }
  await openHome()
  await until(has('enable StrataSecurity'),'unselected guidance')
  await click('a[href="/plugins"]')
  await select(ids[1])
  await click('a[href="/service"]')
  await press('Live')
  await openMarket(ids[1])
  await press('Check security status')
  await until(rows+'.length>=6','real security settings')
  assert(!await evaluate(has('Process sample #')))
  if(!linux){
    assert(await evaluate(has('TPM service configuration')))
    for(const title of ['Defender TamperProtection registry value','BitLocker BootStatus registry value']){
      const status=await evaluate(rows+'.find(r=>r.innerText.includes('+JSON.stringify(title)+'))?.lastElementChild.innerText')
      assert(['Present','Unavailable'].includes(status),'registry observation reported as operational state')
    }
  }
  assert.equal(pids(await state())[0],null)
  await press('Certificates')
  assert(await evaluate(rows+'.some(r=>r.innerText.includes("count=")||r.innerText.includes("registry_key_unavailable"))'))
  await press('Clear')
  await until(rows+'.length===0','clear results')
  console.log('PASS Security independent, no process opt-in, policy and certificate observations')
  await click('a[href="/plugins"]')
  await choose(ids[0])
  const scopeLink='Array.from(document.querySelectorAll("#plugin-details a")).find(e=>e.pathname==="/settings")'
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
  await select(ids[0])
  await until('fetch("/state").then(r=>r.json()).then(s=>s.plugins.filter(p=>p.phase==="running").length===2)','both running')
  const before=pids(await state())
  assert(before.every(p=>p>0))
  execFileSync('rustc',['--crate-name','view_probe','plugins/strata-apps/tests/support/sample_app.rs','-o',program],{stdio:'inherit'})
  fs.copyFileSync(program,outside)
  const denied=await start(outside)
  const second=path.join(path.dirname(program),'another',file)
  fs.mkdirSync(path.dirname(second))
  fs.copyFileSync(program,second)
  const expected=[await start(program),await start(second)]
  const marker=path.join(path.dirname(program),'policy-review.txt')
  fs.writeFileSync(marker,'fixture only')
  const verify=async zh=>{
    const label=zh?'进程样本 #':'Process sample #'
    await until(has(label)+' && '+rows+'.length>5','process observation')
    const content=await evaluate('document.querySelector("main").innerText')
    for(const pid of expected)assert(content.includes('PID '+pid))
    assert(!content.includes('PID '+denied))
    assert(content.includes('policy-review.txt')&&!content.includes('fixture only'))
    const sequence=Number(content.split(label)[1].match(/^\d+/)[0])
    assert(sequence>0)
    return sequence
  }
  const inspect=async zh=>{
    await press(zh?'选择文件或目录 · 0/4':'Choose files or folders · 0/4')
    await input(zh?'main input[aria-label="本机文件或目录完整路径"]':'main input[aria-label="Full local file or folder path"]',marker)
    await press(zh?'添加路径':'Add path')
    await flag(zh?'包含范围内进程加载的文件':'Include files loaded by processes in scope')
    await press(zh?'检查安全状况':'Check security status')
    return await verify(zh)
  }
  await openHome()
  const firstSolo=await inspect(false)
  const readyCheck='Array.from(document.querySelectorAll("main button")).some(b=>b.innerText.trim()==="Check again and compare" && !b.disabled)'
  console.log('COHORT BEFORE',await evaluate('Array.from(document.querySelectorAll("main button")).slice(0,4).map(b=>[b.innerText.trim(),b.disabled])'))
  await until(readyCheck,'initial check and refresh completed')
  const together=async args=>{
    const post=async data=>{
      const r=await fetch('/command',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(data)})
      return [r.status,await r.json()]
    }
    const button=Array.from(document.querySelectorAll('main button')).find(b=>b.innerText.trim()==='Check again and compare'&&!b.disabled)
    if(!button)return {missingButton:true}
    const earlier=post({...args,paths:[]})
    await new Promise(r=>setTimeout(r,15))
    const others=[post(args),post(args)]
    button.click()
    others.push(post(args))
    const out=await Promise.all(others)
    const [s,previous]=await earlier
    const result=[]
    for(const [status,data] of out){
      if(status!==200)return {status,error:data.error}
      const loaded=data.items.filter(i=>i.kind==='module')
      const attrs=data.items.filter(i=>i.kind==='acl')
      result.push([data.processSequence,data.sampledNs,data.observedNs,data.requests,attrs.length,
        loaded.map(i=>Number(i.id.split('@')[0])).sort((a,b)=>a-b), 'inspection' in data, data.securityPid,data.sourcePid])
    }
    return {s,earlier:previous.processSequence,alone:previous.requests,paths:previous.items.filter(i=>i.kind==='acl').length,result}
  }
  const args={command:'security-view',sourcePid:before[0],securityPid:before[1],paths:[marker]}
  const group=await evaluate('('+together.toString()+')('+JSON.stringify(args)+')')
  assert.equal(group?.s,200,JSON.stringify(group))
  assert.equal(group.alone,1)
  assert.equal(group.paths,0)
  assert.equal(group.result.length,3)
  for(const row of group.result){
    assert.deepEqual(row,group.result[0])
    assert.deepEqual(row.slice(3),[4,1,[...expected].sort((a,b)=>a-b),false,before[1],before[0]])
  }
  const groupSeq=Number(group.result[0][0])
  assert(groupSeq>Number(group.earlier)&&Number(group.earlier)>firstSolo)
  await until(has('Process sample #'+groupSeq)+' && '+has('Shared by 4 requests'),'shared Security observation')
  assert.equal(await verify(false),groupSeq)
  await resize(480)
  await layout('shared readers','en',(await evaluate('document.documentElement.dataset.theme')))
  await screenshot('group480')
  await resize(1340)
  await openMarket(ids[1])
  await until(rows+'.length===0 && !'+has('policy-review.txt'),'clear on leaving Security')
  await press('Check security status')
  await until(rows+'.length>=6','independent after shared')
  assert(!await evaluate(has('Process sample #')))
  await press('Clear')
  console.log('PASS COHORT SECURITY',firstSolo,group.earlier,groupSeq,'4 real readers, distinct earlier paths, current PIDs, independent after navigation')
  let n=0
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
      fs.chmodSync(marker,0o644)
      const first=await inspect(zh)
      await wait(1100)
      assert.equal(await verify(zh),first)
      await press(zh?'加载文件':'Loaded files')
      assert(await evaluate(rows+'.length>=2'))
      assert(await evaluate(rows+'.every(r=>r.innerText.includes("PID "))'))
      const filter=zh?'筛选名称、状态或路径':'Filter by name, status or path'
      await input('main input[aria-label="'+filter+'"]','no-match-123!-test')
      await until(has(zh?'当前筛选下没有结果':'No entries match these filters'),'filter')
      await input('main input[aria-label="'+filter+'"]','')
      await until(rows+'.length>=2','reset filter')
      fs.chmodSync(marker,0o444)
      await press(zh?'重新检查并对比':'Check again and compare')
      await until(has(zh?'项区别':'difference'),'compare real readings')
      if(!zh)assert(!/\b1 differences\b/.test(await evaluate('document.querySelector("main").innerText')))
      const after=await verify(zh)
      assert(after>first)
      await flag(zh?'只看区别':'Differences only')
      assert(await evaluate(has('policy-review.txt')))
      assert(await evaluate(has(zh?'上次':'Previous')))
      await press(zh?'文件属性':'Attributes')
      assert.equal(await evaluate(rows+'.length'),1)
      assert.deepEqual(pids(await state()),before)
      await evaluate('document.querySelector("main h1").scrollIntoView({block:"start"})')
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]){
        await resize(width)
        if((width===1340&&n===0)||(width===480&&n===4)||(width===1590&&n===2))await screenshot('sec'+width)
        await layout('result',language,theme)
      }
      await resize(1340)
      const toggle=zh?'button[aria-label="折叠侧边栏"]':'button[aria-label="Toggle sidebar"]'
      await click(toggle)
      await layout('collapsed',language,theme)
      await click(toggle)
      await press(zh?'清空':'Clear')
      await until(rows+'.length===0','cleared')
      assert(!await evaluate(has('view-probe')))
      fs.chmodSync(marker,0o644)
      console.log('PASS SECURITY',language,theme,first,after,'two PIDs, excluded sibling, real file comparison, filters, 14 widths, sidebars')
      n++
    }
  }
  await command('set-language',{language:'en'})
  await call('Page.reload',{})
  await wait(780)
  await openMarket(ids[0])
  await press('Choose files or folders · 0/4')
  await input('main input[aria-label="Full local file or folder path"]',outside)
  await press('Add path')
  await press('Check security status')
  await until(has('Check the monitoring scope'),'out of scope')
  assert.equal(await evaluate(rows+'.length'),0)
  await press('Clear')
  await inspect(false)
  await command('pause-sampler',{plugin:ids[0],pid:before[0]})
  await until(has('Enable or resume StrataProcess')+' && '+rows+'.length===0','pause clears previous table')
  await press('Check security status')
  await until(rows+'.length>=6','independent while paused')
  const saved=await evaluate(rows+'.map(r=>r.innerText)')
  await command('resume-sampler',{plugin:ids[0],pid:before[0]})
  await until('!'+has('Enable or resume StrataProcess'),'resume Process without touching independent results')
  assert.deepEqual(await evaluate(rows+'.map(r=>r.innerText)'),saved)
  await command('pause-sampler',{plugin:ids[0],pid:before[0]})
  await until(has('Enable or resume StrataProcess'),'pause Process independently')
  assert.deepEqual(await evaluate(rows+'.map(r=>r.innerText)'),saved)
  console.log('PASS independent results survived Process transitions while linked results cleared')
  assert(!await evaluate(has('view-probe')))
  await click('a[href="/plugins"]')
  await choose(ids[0])
  await press('Resume this plugin')
  await openMarket(ids[1])
  await inspect(false)
  await command('set-scope',{roots:[path.join(process.env.RUNNER_TEMP,"view-scope")],watchProcesses:false})
  await until(rows+'.length===0 && !'+has('view-probe'),'scope release')
  const after=pids(await state())
  assert.equal(after[0],null)
  assert(after[1]>0)
  console.log('PASS denied path, pause clears modules, resume through GUI, scope revoked and independent Security retained')
  await click('a[href="/service"]')
  await press('Stop')
  await until('fetch("/state").then(r=>r.json()).then(s=>s.run==="stopped")','global stop')
  console.log('Console exception or warning events',JSON.stringify(errors))
  assert.equal(errors.length,0)
} finally {
  for(const proc of children)if(proc.exitCode===null)proc.stdin.end()
  socket?.close()
  browser?.kill()
  app.kill()
}
