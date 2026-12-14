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
  // AG-65 d9f851db15142914d4af39be5236ee97a8eb6ea2. Drive only this fixture's visible local shell.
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
  const layout=async (phase,language,theme)=>{
    const report=await evaluate('(()=>{const main=document.querySelector("main");let overflow=Array.from(main.querySelectorAll("section,div.glass,button,table,th,td,p,pre,input,summary")).filter(e=>e.getBoundingClientRect().width && (e.clientWidth+2<e.scrollWidth||e.getBoundingClientRect().right>main.getBoundingClientRect().right+2||e.getBoundingClientRect().left<main.getBoundingClientRect().left-2)).map(e=>[e.tagName,e.id,e.className,e.clientWidth,e.scrollWidth]).slice(0,6);return {width:innerWidth,doc:document.documentElement.scrollWidth,area:main.clientWidth,content:main.scrollWidth,overflow,theme:document.documentElement.dataset.theme,language:document.documentElement.lang}})()')
    assert.equal(report.theme,theme)
    assert.equal(report.language,language)
    assert(report.width>=report.doc && report.content<=report.area+2 && !report.overflow.length,phase+' '+JSON.stringify(report))
    assert(!await evaluate(has('not-authorized-076')))
  }
  await click('a[href="/history"]')
  await until('!!document.querySelector("main a[href=\'/settings\']")','locked recovery path')
  assert(!await evaluate('!!document.querySelector("#history-text")'))
  await click('main a[href="/settings"]')
  await input('main input[type="password"]',secret)
  await press("Unlock Vault")
  await until('!document.querySelector("main input[type=password]")','unlocked vault')
  console.log('PASS locked before read and unlocked in Settings')
  for(const language of ['en','zh-CN']){
    await command('set-language',{language})
    const zh=language==='zh-CN'
    const labels=zh?['检索','下一页','上一页','首页','末页','返回检索结果','清空','刷新结果','采集缺口']:['Search','Next','Previous','First','Last','Back to results','Clear','Refresh results','Collection gaps']
    const [search,next,prev,first,last,back,clear,refresh,gaps]=labels
    for(const theme of ['black-acrylic','white-acrylic','liquid-glass']){
      await command('set-theme',{theme})
      await call('Page.reload',{})
      await wait(780)
      await resize(1340)
      await click('a[href="/history"]')
      await until('!!document.querySelector("#history-text")','history navigation')
      await input('#history-kind','application')
      await press(search)
      await until('document.querySelectorAll("main tbody tr").length===24','first 24 objects')
      await until(has('Aurora Studio'),'saved object')
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]){
        await resize(width)
        await layout('search',language,theme)
        if(linux && theme==='white-acrylic'&&language==='zh-CN'&&[640,1340].includes(width)){
          await evaluate('document.querySelector("main").scrollTop=0')
          await wait(240)
          await screenshot('LIST'+width)
        }
      }
      await resize(1024)
      await press('Workspace 04')
      await until(has(zh?'无法确定事件归属':'The device is uncertain'),'multi-device disclosure')
      assert(!await evaluate(has('conflicting')))
      assert(!await evaluate(has('foreign')))
      await press(back)
      await press(next)
      await until(has('Workspace 24'),'next key')
      await press(prev)
      await until(has('Aurora Studio'),'previous key')
      await press(last)
      await until(has('Workspace 55'),'last key')
      await press(first)
      await until(has('Aurora Studio'),'first key')
      await press('Aurora Studio')
      await until(has('1700000000000000067'),'exact latest nanoseconds')
      await until(has('9007199254741059'),'exact latest sequence')
      await until(has('trust.confirmed'),'latest evidence')
      await click('main details summary')
      await until(has('9007199254740993'),'exact body integer')
      for(const width of [1590,1536,1535,1340,1024,1023,920,780,761,760,640,561,560,480]) {
        await resize(width)
        await layout('detail',language,theme)
        if(!linux&&theme==='liquid-glass'&&language==='en'&&width===1340){
          await evaluate('document.querySelector("main").scrollTop=0')
          await wait(230)
          await screenshot('DETAIL')
        }
      }
      await resize(1024)
      await press(prev)
      await until(has('1700000000000000043'),'previous event')
      await press(first)
      await until(has('1700000000000000001'),'first event')
      await press(next)
      await until(has('1700000000000000025'),'next event')
      await press(last)
      await until(has('1700000000000000067'),'last event')
      await press('Harbor Viewer · application')
      await until(has('app.001'),'linked profile')
      await until(has(zh?'此时段没有关联事件':'No related events'),'empty related events')
      await press(back)
      await press(gaps)
      await until('document.querySelectorAll("main tbody tr").length===2','two recorded gaps')
      await until(has('winstrata.modes'),'source of gaps')
      await press(back)
      await press(refresh)
      await until(has('Aurora Studio'),'refreshed')
      await press(clear)
      await input('#history-text','no-such-result')
      await press(search)
      await until(has(zh?'没有匹配对象':'No matching objects'),'empty result')
      await press(clear)
      await input('#history-from','2025-01-01T12:00')
      await input('#history-through','2024-12-31T23:59')
      await press(search)
      await until(has(zh?'请选择有效的本地时间':'Choose valid local times'),'reversed range')
      await press(clear)
      await input('#history-source','strata.trust')
      await input('#history-text','trust.confirmed')
      await press(search)
      await until('document.querySelectorAll("main tbody tr").length===1','source + event')
      await until(has('Aurora Studio'),'matched event')
      await click('button[aria-label="'+(zh?'折叠侧边栏':'Toggle sidebar')+'"]')
      await layout('collapsed',language,theme)
      await click('a[href="/settings"]')
      await resize(480)
      await click('button[aria-label="'+(zh?'折叠侧边栏':'Toggle sidebar')+'"]')
      const item='Array.from(document.querySelectorAll("[role=dialog] button")).find(b=>b.innerText.includes("/history")&&b.getBoundingClientRect().width>0)'
      await until('!!('+item+')','page in narrow navigation')
      await evaluate('('+item+').click()')
      await until('!!document.querySelector("#history-text")','reopened from the compact navigation')
      await wait(380)
      await layout('compact search',language,theme)
      await resize(1024)
      assert(!await evaluate(has('Aurora Studio')))
      console.log('PASS',language,theme,'objects/events/gaps/links/precision/filters/ambiguous-device/clear/reopen/14 widths')
    }
  }
  await click('a[href="/settings"]')
  await press('立即锁定')
  await until('!!document.querySelector("main input[type=password]")','locked')
  await click('a[href="/history"]')
  assert(!await evaluate('!!document.querySelector("#history-text")'))
  assert(!await evaluate(has('Aurora Studio')))
  console.log('PASS lock clears history')
  console.log('Console exception or warning events',JSON.stringify(errors))
  assert.equal(errors.length,0)
} finally {
  socket?.close()
  browser?.kill()
  app.kill()
}
