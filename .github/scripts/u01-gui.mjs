// Disposable, no-token CI host. Limit test control to the loopback WebView2 of this test process.
import { spawn } from 'node:child_process'
import { setTimeout as wait } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { createInterface } from 'node:readline'
import { once } from 'node:events'
const linux=process.platform==='linux'
if (linux) assert(!(await import('node:fs')).existsSync(process.env.RUNNER_TEMP+'/scratch'))
const app = spawn(linux?'target/debug/winstrata-desktop':'target/debug/winstrata-desktop.exe', [], {env: {
  XDG_STATE_HOME:process.env.RUNNER_TEMP+'/scratch',
  ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=19761 --remote-debugging-address=127.0.0.1'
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
  // Platform record 129a5f163f035379dbd1350e3153a7357cb47e1c. Use a fresh runner account and data root.
  const fs=await import('node:fs')
  const path=await import('node:path')
  const root=fs.mkdtempSync(path.join(process.env.RUNNER_TEMP,'pulse-'))
  const data=path.join(root,'data')
  const scope=path.join(root,'scope')
  fs.mkdirSync(data)
  fs.mkdirSync(scope)
  async function command(command, opts={}) {
    const body=JSON.stringify(JSON.stringify({command,...opts}))
    const r=await evaluate('(async()=>{const r=await fetch("/command",{method:"POST",headers:{"Content-Type":"application/json"},body:'+body+'}); return [r.status,await r.json()]})()')
    assert.equal(r?.[0],200,command+' '+JSON.stringify(r?.[1]?.error))
    return r[1]
  }
  await command('choose-location',{root:data,language:'en'})
  if(linux) assert.equal(fs.statSync(process.env.RUNNER_TEMP+'/scratch').mode & 0o777,0o700)
  await command('opt-in',{ids:['strata.pulse','strata.health','strata.budget']})
  await command('set-scope',{roots:[scope]})
  for (const step of ['retention','boot','encryption','mcp','baseline']) {
    if(step==='encryption') await command('enable-encryption',{password:crypto.randomUUID(),autoLockSeconds:0})
    else await command('skip-onboarding',{step})
  }
  await command('start-live')
  await wait(3200)
  const result=await command('pulse-query')
  assert.equal(result.history,'live_only')
  assert(result.readings.some(r=>r.id==='memory.total.bytes' && r.value>0))
  console.log('Pulse live only, fields',result.readings.length)
  const latest=()=>command('pulse-query')
  let initialSensor=result.readings.find(r=>r.id==='sensor.temperature.max.millic')
  if(linux && initialSensor?.status==='measured'){
    await wait(450)
    initialSensor=(await latest()).readings.find(r=>r.id==='sensor.temperature.max.millic')
    assert.equal(initialSensor.status,'cached')
  }
  if(linux && initialSensor?.status==='cached'){
    assert(Number.isSafeInteger(initialSensor.observedAtMs))
    assert(Number.isSafeInteger(initialSensor.value))
  }
  console.log('Sensor state',initialSensor?.status,initialSensor?.source)
  for(const language of ['en','zh-CN']){
    await command('set-language',{language})
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(760)
      const timeLabel=language==='en'?'Last read ':'上次测量 '
      await click('a[href="/"]')
      await until('document.querySelectorAll(".ws-bento-top .ws-bento-card").length===3','overview')
      for(const width of [1340,1024,920,780,640,480]){
        await call('Emulation.setDeviceMetricsOverride',{width,height:815,deviceScaleFactor:1,mobile:false})
        await wait(110)
        const sizes=await evaluate('(()=>{const r=document.querySelector(".ws-thermo-grid").closest(".ws-bento-card"),b=r.getBoundingClientRect();return [r.clientHeight,r.scrollHeight,r.clientWidth,r.scrollWidth,r.querySelector(".ws-bento-foot").getBoundingClientRect().bottom<=b.bottom+1,document.documentElement.scrollWidth<=innerWidth]})()')
        if(sizes[1]>sizes[0]+1 || sizes[3]>sizes[2]+1)console.log("Overflow",await evaluate('(()=>{const r=document.querySelector(".ws-thermo-grid").closest(".ws-bento-card");return Array.from(r.querySelectorAll("*")).filter(e=>e.getBoundingClientRect().right>r.getBoundingClientRect().right+1).map(e=>[e.tagName,e.className])})()'))
        assert(sizes[1]<=sizes[0]+1 && sizes[3]<=sizes[2]+1 && sizes[4]&&sizes[5],'overview clipped at '+width+' '+JSON.stringify(sizes))
      }
      await call('Emulation.setDeviceMetricsOverride',{width:780,height:815,deviceScaleFactor:1,mobile:false})
      if (linux && initialSensor?.status==='cached'){
        await until('document.body.innerText.includes('+JSON.stringify(timeLabel)+')','temperature time on Overview')
        if(theme==='white-acrylic' && language==='zh-CN'){
          const card='document.querySelector(".ws-thermo-grid").closest(".ws-bento-card")'
          await evaluate('('+card+').scrollIntoView({block:"center"})')
          await wait(400)
          const clip=await evaluate('(()=>{const r=('+card+').getBoundingClientRect();return {x:Math.max(0,r.x),y:Math.max(0,r.y),width:Math.min(innerWidth-Math.max(0,r.x),r.width),height:Math.min(innerHeight-Math.max(0,r.y),r.height),scale:1}})()')
          const shot=await call('Page.captureScreenshot',{format:'png',clip})
          for(const chunk of shot.data.match(/.{1,1800}/g)) console.log('TBL900',chunk)
        }
      }
      await click('a[href="/telemetry"]')
      const visible='document.body.innerText.includes('+JSON.stringify(language==='en'?'The vault is enabled':'保险库已启用')+')'
      await until(visible,'vault notice')
      const refresh=JSON.stringify(language==='en'?'Refresh':'刷新')
      const button='Array.from(document.querySelectorAll("button")).find(b=>b.innerText.trim()==='+refresh+' && !b.disabled)'
      await until('!!('+button+')','refresh control')
      await evaluate('('+button+').click()')
      await until('!!('+button+')','refresh settled')
      await until('Array.from(document.querySelectorAll("h1")).some(e=>/Pulse, Health|性能脉搏/.test(e.innerText)) && document.querySelectorAll("tbody tr").length>=8','metric rows')
      if(linux && initialSensor?.status==='cached'){
        const row='Array.from(document.querySelectorAll("tbody tr")).find(r=>r.innerText.includes('+JSON.stringify(initialSensor.source)+'))'
        await until('('+row+')?.innerText.includes('+JSON.stringify(timeLabel)+')','cached sensor time')
        assert(await evaluate('('+row+').innerText.includes("°C")'))
        assert.equal((await latest()).history,'live_only')
      }
      for(const width of [1340,1024,920,780,640]){
        await call('Emulation.setDeviceMetricsOverride',{width,height:815,deviceScaleFactor:1,mobile:false})
        await wait(230)
        if(theme==='white-acrylic' && (width===1340||width===640) && ((linux&&language==='zh-CN')||(!linux&&language==='en'))){
          await evaluate('document.querySelector("tbody").scrollIntoView({block:"center"})')
          await wait(260)
          const clip=await evaluate('(()=>{const r=document.querySelector("tbody").closest("table").getBoundingClientRect();return {x:Math.max(0,r.x), y:Math.max(0,r.y), width:Math.min(innerWidth-Math.max(0,r.x), r.width),height:Math.min(innerHeight-Math.max(0,r.y),r.height),scale:1}})()')
          const image=await call('Page.captureScreenshot',{format:'png',clip})
          for(const chunk of image.data.match(/.{1,1800}/g)) console.log('TBL'+width,chunk)
        }
        assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth && document.querySelector(".ws-page-head").getBoundingClientRect().right <= innerWidth'),true)
      }
      await click('a[href="/settings"]')
      await click('a[href="/telemetry"]')
      await until(visible,'reopened notice')
      console.log("PASS protected Pulse",language,theme,'5 widths and reopen')
    }
  }
  console.log('Console exception or warning events',JSON.stringify(errors))
  assert(!errors.some(e=>e[0]==='Runtime.exceptionThrown'||e[1]==='error'))
  await command('stop')
  const state=fs.readdirSync(data).map(name=>path.join(data,name,'plugins','state','strata.pulse')).find(p=>fs.existsSync(p))
  assert(state)
  assert(fs.existsSync(path.join(state,'released')))
  assert(!fs.readdirSync(state).some(n=>/^(history|latest|samples|peaks)/.test(n)))
  console.log('PASS no plaintext Pulse snapshots or history after stop')
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
