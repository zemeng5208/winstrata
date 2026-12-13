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
  await click('a[href="/settings"]')
  await click('a[href="/self-usage"]')
  const host="Array.from(document.querySelectorAll('tbody tr')).find(r=>r.cells[0].innerText==='WinStrata')"
  console.log("rows, host position, alerts",await evaluate("[document.querySelectorAll('tbody tr').length, Array.from(document.querySelectorAll('tbody tr')).findIndex(r=>r.cells[0].innerText==='WinStrata'), document.querySelectorAll('[role=alert]').length]"))
  await until("!!"+host,'host row')
  await until("!!"+host+"?.cells[2].innerText.match(/^[0-9.]+$/)",'cores after second sample')
  console.log("host CPU, RSS and IO",await evaluate("Array.from("+host+".cells).slice(2).map(c=>c.innerText)"))
  const clickText=async names=>{
    const find='Array.from(document.querySelectorAll("button")).find(b=>'+JSON.stringify(names)+'.includes(b.innerText.trim()))'
    await until('!!'+find,'button '+names.join('/'))
    await evaluate(find+'.click()')
    await wait(350)
  }
  await clickText(['Pause updates','暂停刷新'])
  await clickText(['Refresh','刷新'])
  await clickText(['Resume updates','恢复刷新'])
  await clickText(['CPU cores','CPU 逻辑核'])
  await click('a[href="/settings"]')
  await click('a[href="/self-usage"]')
  await until("!!document.querySelector('tbody td')",'reopened')
  assert.equal(await evaluate('document.documentElement.scrollWidth > innerWidth'),false)
  console.log('PASS Settings > Self-monitoring, two samples, pause, refresh, resume, sort, reopen')
} finally {
  socket?.close()
  app.kill()
}
