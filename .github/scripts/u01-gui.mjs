// Disposable, no-token CI host. Limit test control to the loopback WebView2 of this test process.
import { spawn } from 'node:child_process'
import { setTimeout as wait } from 'node:timers/promises'
import assert from 'node:assert/strict'
const app = spawn('target/debug/winstrata-desktop.exe', [], {env: {
  ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=19761 --remote-debugging-address=127.0.0.1'
}})
let socket
try {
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
  const call=(method,params)=>new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>reject(new Error('timeout '+method)),12000)
    socket.onmessage=e=>{
      const response=JSON.parse(e.data)
      if(response.id!==id) return
      clearTimeout(timer)
      if(response.error||response.result.exceptionDetails) reject(new Error('test command failed '+method))
      else resolve(response.result)
    }
    socket.send(JSON.stringify({id:++id,method,params}))
  })
  const evaluate=async expression=>(await call('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true})).result.value
  const until=async (expr,label)=>{
    for(let i=0;i<48;i++){if(await evaluate(expr)) return;await wait(150)}
    throw new Error('missing '+label)
  }
  async function click(selector) {
    const el='document.querySelector('+JSON.stringify(selector)+')'
    await until('!!'+el,selector)
    await evaluate(el+'.click()')
    await wait(350)
  }
  await until("!!document.querySelector('a[href=\"/settings\"]')","Settings")
  console.log("WebView2",await evaluate('navigator.userAgent'),await evaluate('[innerWidth,innerHeight]'))
  // Platform record 097d2f64a30d8b428af3f3c67b62904170246af3. Use a fresh runner account and data root.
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
  for(const language of ['en','zh-CN']){
    await command('set-language',{language})
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(760)
      await click('a[href="/telemetry"]')
      const visible='document.body.innerText.includes('+JSON.stringify(language==='en'?'The vault is enabled':'保险库已启用')+')'
      await until(visible,'vault notice')
      for(const width of [1340,1024,920,780,640]){
        await call('Emulation.setDeviceMetricsOverride',{width,height:815,deviceScaleFactor:1,mobile:false})
        await wait(230)
        assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth && document.querySelector(".ws-page-head").getBoundingClientRect().right <= innerWidth'),true)
      }
      await click('a[href="/settings"]')
      await click('a[href="/telemetry"]')
      await until(visible,'reopened notice')
      console.log("PASS protected Pulse",language,theme,'5 widths and reopen')
    }
  }
  await command('stop')
  const state=fs.readdirSync(data).map(name=>path.join(data,name,'plugins','state','strata.pulse')).find(p=>fs.existsSync(p))
  assert(state)
  assert(fs.existsSync(path.join(state,'released')))
  assert(!fs.readdirSync(state).some(n=>/^(history|latest|samples|peaks)/.test(n)))
  console.log('PASS no plaintext Pulse snapshots or history after stop')
} finally {
  socket?.close()
  app.kill()
}
