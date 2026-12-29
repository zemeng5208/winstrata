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
app.stderr.setEncoding('utf8')
app.stderr.on("data",lines=>{for(const line of lines.split(/\r?\n/))if(/^TIMING [A-Za-z0-9._ =:-]+$/.test(line))console.log(line)})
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
  // AG-65 15d74ebe4ee47640aa2958a78652fd80ecf677cd. Drive only this fixture's visible local shell.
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
  const ids=['strata.process','strata.dependency']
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
  await until('!!('+scopeLink+')','open scope from Dependency')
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
    await click('#plugin-details a[href="/activity/dependencies"]')
  }
  const openHome=async ()=>{
    await click('a[href="/activity"]')
    await click('main a[href="/activity/dependencies"]')
  }
  await openMarket(ids[1])
  await press('List running programs')
  await until(has('Check the scope or start a program'),'empty')
  console.log('PASS consent, market, empty result')
  await press('Clear selection and results')
  execFileSync('rustc',['--crate-name','view_probe','plugins/strata-apps/tests/support/sample_app.rs','-o',program],{stdio:'inherit'})
  fs.copyFileSync(program,outside)
  const denied=await start(outside)
  const second=path.join(path.dirname(program),'another',file)
  fs.mkdirSync(path.dirname(second))
  fs.copyFileSync(program,second)
  const expected=[await start(program),await start(second)]
  const rows='Array.from(document.querySelectorAll("main tbody tr"))'
  const checks='Array.from(document.querySelectorAll(\'main [role="checkbox"][aria-label]\')).filter(e=>e.getAttribute("aria-label").includes("view-probe"))'
  const pick=async (zh=false,count=2)=>{
    await press(zh?'列出运行程序':'List running programs')
    await until(checks+'.length==='+count,'in-scope executable files')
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
    assert(await evaluate(has(zh?'采样完成于':'Sample completed')))
    assert(await evaluate(has(zh?'如果刚启动或关闭了程序':'If you just started or closed a program')))
    const sample=zh?'进程样本 #':'Process sample #'
    const seq=await evaluate('document.querySelector("main").innerText.split('+JSON.stringify(sample)+')[1]?.match(/^[0-9]+/)?.[0]')
    assert(Number(seq)>0)
    return Number(seq)
  }
  const together=async (label,op,paths=[])=>{
    const run=async (label,args)=>{
      const post=async data=>{
        const r=await fetch('/command',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(data)})
        return [r.status,await r.json()]
      }
      const {command,sourcePid,dependencyPid}=args, base={command,sourcePid,dependencyPid}
      const button=Array.from(document.querySelectorAll('main button')).find(b=>b.innerText.trim()===label&&!b.disabled)
      if(!button)return null
      // A timer cannot prove that a list request has sealed. Require its full
      // response first. An independent real graph holds the host while the list
      // readers register. A graph group already has a distinct preceding list.
      const earlier=post({...base,op:'programs'})
      let active=null
      if(args.op==='programs'){
        const [prior,list]=await earlier
        if(prior!==200||list.requests!==1||list.paths.length!==2)return {prior,error:list.error,count:list.requests}
        active=post({...base,op:'trace',paths:[list.paths[0]]})
      }
      await new Promise(r=>setTimeout(r,15))
      const others=[post(args),post(args)]
      button.click()
      others.push(post(args))
      const out=await Promise.all(others)
      const [s,previous]=await earlier
      if(active){
        const [status,graph]=await active
        if(status!==200||!graph.sample||graph.reader!==undefined||graph.requests!==undefined||
           !(Number(graph.processSequence)>Number(previous.sequence)))return {status,error:graph.error,stage:'independent graph'}
        const [released]=await post({...base,op:'clear',sample:graph.sample})
        const [replay]=await post({...base,op:'page',sample:graph.sample,paths:[previous.paths[0]],offset:0})
        if(released!==200||replay!==400)return {released,replay}
        previous.sequence=graph.processSequence
      }
      const result=[]
      for(const [status,data] of out){
        if(status!==200)return {status,error:data.error}
        if(args.op==='programs'){
          result.push([data.sequence,data.requests,data.paths.length])
        }else{
          const {reader,requests,sample,processSequence}=data
          let page=data, rows=[]
          for(;;){
            if(page.sample!==sample||page.reader!==reader||page.processSequence!==processSequence)return {mismatch:true}
            rows.push(...page.rows)
            if(page.next===null)break
            if(page.next!==rows.length||page.next>=512)return {badPage:true}
            const [status,more]=await post({...args,op:'page',offset:page.next,reader,sample})
            if(status!==200)return {page:status,error:more.error}
            page=more
          }
          const [cleared]=await post({...base,op:'clear',reader,sample})
          const [replay]=await post({...args,op:'page',offset:0,reader,sample})
          result.push([processSequence,requests,reader,rows.length===data.total,cleared,replay,rows.filter(r=>r.kind==='process').map(r=>r.pid).sort()])
        }
      }
      return {s,earlier:previous.sequence,result}
    }
    const args={command:'shared-dependencies',sourcePid:before[0],dependencyPid:before[1],op,...(paths.length?{paths}:{})}
    const startTime=performance.now()
    const info=await evaluate('('+run.toString()+')('+JSON.stringify(label)+','+JSON.stringify(args)+')')
    console.log('COHORT_TIMING',op,Math.round(performance.now()-startTime),info?.s,info?.status,info?.error)
    assert.equal(info?.s,200,JSON.stringify(info))
    assert.equal(info.result.length,3)
    for(const row of info.result){
      assert.equal(row[0],info.result[0][0])
      assert.equal(row[1],4)
      if(op==='programs')assert.equal(row[2],2)
      else{
        assert.deepEqual(row.slice(3,6),[true,200,400])
        assert.deepEqual(row[6],[...expected].sort())
      }
    }
    assert(Number(info.result[0][0])>Number(info.earlier))
    if(op==='trace')assert.equal(new Set(info.result.map(r=>r[2])).size,3)
    return Number(info.result[0][0])
  }
  await press('List running programs')
  await until(checks+'.length===2','both cold-start programs')
  const coldPaths=await evaluate(checks+'.map(e=>e.getAttribute("aria-label"))')
  for(const i of [0,1]){await evaluate(checks+'['+i+'].click()');await wait(110)}
  const coldGraph=await together('Check dependencies','trace',coldPaths)
  assert.equal(await verify(),coldGraph)
  await until(has('Shared by 4 requests'),'cold-start reader count')
  await press('Clear selection and results')
  await until(rows+'.length===0','cold-start graph released')
  console.log('PASS COLD graph',coldGraph,'4 real readers, pages, independent clear, replay denied')
  const seqList=await together('List running programs','programs')
  assert(seqList>coldGraph)
  await until(has('Program list #'+seqList)+'&&'+has('Shared by 4 requests'),'shared program list')
  const chosen=await evaluate(checks+'.map(e=>e.getAttribute("aria-label"))')
  assert.equal(chosen.length,2)
  for(const i of [0,1]){await evaluate(checks+'['+i+'].click()');await wait(110)}
  const seqGraph=await together('Check dependencies','trace',chosen)
  assert.equal(await verify(),seqGraph)
  assert(seqGraph>seqList)
  await until('document.querySelector("main").innerText.split("Shared by 4 requests").length===3','both reader counts')
  await resize(480)
  await layout('shared readers','en',(await evaluate('document.documentElement.dataset.theme')))
  await screenshot('group480')
  await resize(1340)
  let prevGraph=seqGraph
  for(let wave=1;wave<=6;wave++){
    const next=await together("Check again and compare","trace",chosen)
    await until(has("Process sample #"+next),'next real process frame')
    assert.equal(await verify(),next)
    assert(next>prevGraph)
    prevGraph=next
  }
  await press('Clear selection and results')
  await until(rows+'.length===0','released own view')
  console.log('PASS COHORT list and graph',seqList,seqGraph,'4 real readers, pages, independent clear, replay denied, UI verified')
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
      await pick(zh)
      const first=await verify(zh)
      await wait(1100)
      assert.equal(await verify(zh),first)
      assert(await evaluate(has(zh?'有同名程序':'Same name in another folder')))
      const flag='Array.from(document.querySelectorAll("main label")).find(e=>e.innerText.includes('+JSON.stringify(zh?'仅看共享':'Shared only')+')).querySelector("button")'
      await evaluate(flag+'.click()')
      await wait(150)
      assert(await evaluate(flag+'.getAttribute("aria-checked")==="true"'))
      assert(await evaluate(rows+'.length>0'))
      assert(await evaluate(rows+'.every(r=>r.cells[2].innerText.includes('+JSON.stringify(zh?'已共享':'Shared')+'))'))
      const filter=zh?'按库文件名筛选':'Filter by library name'
      await input('main input[aria-label="'+filter+'"]','no-match-123!-test')
      await until(has(zh?'没有匹配的库':'No matches.'),'filter')
      await input('main input[aria-label="'+filter+'"]','')
      await until(rows+'.length>0','filter reset')
      await press(zh?'重新检查并对比':'Check again and compare')
      const second=await verify(zh)
      assert(second>first)
      assert.deepEqual(pids(await state()),before)
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]){
        await resize(width)
        if((width===1340&&n===0)||(width===480&&n===4)||(width===1590&&n===2))await screenshot('deps'+width)
        await layout('result',language,theme)
      }
      await resize(1340)
      const toggle=zh?'button[aria-label="折叠侧边栏"]':'button[aria-label="Toggle sidebar"]'
      await click(toggle)
      await layout('collapsed',language,theme)
      await click(toggle)
      assert.equal(await verify(zh),second)
      await press(zh?'清除选择和结果':'Clear selection and results')
      await until(rows+'.length===0','cleared')
      assert(!await evaluate(has('view-probe')))
      console.log('PASS MODULES',language,theme,first,second,'two files, two PIDs, excluded sibling, loaded libraries, filters, 14 widths, sidebars')
      n++
    }
  }
  await command('set-language',{language:'en'})
  await call('Page.reload',{})
  await wait(780)
  await openMarket(ids[0])
  await pick()
  await verify()
  await command('pause-sampler',{plugin:ids[0],pid:before[0]})
  await until(has('Collection is paused'),'revoked visible graph on pause')
  assert(!await evaluate(has('view-probe')))
  await click('a[href="/plugins"]')
  await choose(ids[0])
  await press('Resume this plugin')
  await openMarket(ids[1])
  await pick()
  const previous=await verify()
  const finish=async child=>{
    const complete=once(child,'exit')
    child.stdin.end()
    assert.equal((await complete)[0],0)
  }
  await finish(children[2])
  const gone=expected.pop()
  await press('Check again and compare')
  await until(has('No running instance observed'),'closed executable')
  assert(!await evaluate(has('PID '+gone)))
  assert((await verify())>previous)
  await press('Clear selection and results')
  await input('main input[aria-label="Full local program path"]',second)
  await press('Add path')
  await press('Check dependencies')
  await until(has('No loaded libraries observed'),'explicit path to stopped program')
  await press('Clear selection and results')
  await input('main input[aria-label="Full local program path"]',outside)
  await press('Add path')
  await press('Check dependencies')
  await until(has('Check that the files exist'),'out-of-scope rejection')
  assert.equal(await evaluate(rows+'.length'),0)
  await press('Clear selection and results')
  await pick(false,1)
  await verify()
  await command('set-scope',{roots:[path.join(process.env.RUNNER_TEMP,"view-scope")],watchProcesses:false})
  await until(has('Choose the program folder'),'revoked visible view on scope change')
  assert(!await evaluate(has('view-probe')))
  assert.deepEqual(pids(await state()),[null,null])
  console.log('PASS revoked on pause, resumed from GUI, revoked scope clears both PIDs and visible result')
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
