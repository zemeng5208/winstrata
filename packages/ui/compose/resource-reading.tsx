import { Link } from '@tanstack/react-router'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '../vendor/shadcn-admin/src/components/ui/card'
import { normalizeDashboard, normalizeUiStyle, postCommand, runningPhase } from './api'
import { requestCount } from './copy'
import { eventTime } from './history-query'
import { pulseValue, resourcePreview, type ResourceIds, type ResourcePreview } from './pulse-series'
import { cardSurface, useHost, usePrivateView, useRefreshState } from './shell'

export function ResourceReading({ zh }: { zh: boolean }) {
  const state = useHost()
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const live = state.run === 'live' && !state.paused && !state.protection?.locked
  const provider = (id: string) => {
    const p = state.plugins.find(item => item.id === id)
    return live && p && !p.pending.length && state.onboarding.optedIn.includes(id) &&
      runningPhase(p) === 'running' ? p.pid : null
  }
  const sourcePid = provider('strata.pulse')
  const healthPid = provider('strata.health')
  const budgetPid = provider('strata.budget')
  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardHeader>
        <CardTitle>{zh ? '资源诊断预览' : 'Resource preview'}</CardTitle>
        <CardDescription>{zh
          ? '一起查看传感器、队列和宿主使用量。预览不写诊断报告，也不调整限额。'
          : 'Check sensor coverage, queues and host usage together. Preview leaves reports and limits unchanged.'}</CardDescription>
      </CardHeader>
      <CardContent className='flex flex-col gap-3'>
        {sourcePid && healthPid && budgetPid ? (
          <Inspection key={JSON.stringify([sourcePid, healthPid, budgetPid, state.onboarding.scope])}
            ids={{ sourcePid, healthPid, budgetPid }} zh={zh} />
        ) : (
          <div className='flex flex-wrap items-center gap-2 text-sm'>
            <p className='text-muted-foreground'>{zh
              ? '在插件中心启用 StrataPulse、StrataHealth 和 StrataBudget，然后开启实时监控。'
              : 'Enable StrataPulse, StrataHealth and StrataBudget in Plugins, then start live monitoring.'}</p>
            <Button size='sm' variant='outline' asChild><Link to='/plugins'>{zh ? '插件中心' : 'Open Plugins'}</Link></Button>
            {!live ? <Button size='sm' variant='outline' asChild><Link to='/service'>
              {zh ? '前往实时监控' : 'Start or resume monitoring'}
            </Link></Button> : null}
          </div>
        )}
      </CardContent>
    </Card>
  )
}

function Inspection({ ids, zh }: { ids: ResourceIds; zh: boolean }) {
  const state = useHost()
  const refresh = useRefreshState()
  const pending = useRef<AbortController | null>(null)
  const [busy, setBusy] = useState(false)
  const [preview, setPreview] = useState<ResourcePreview | null>(null)
  const [error, setError] = useState('')
  const cancel = useCallback(() => {
    pending.current?.abort()
    pending.current = null
  }, [])
  const clear = useCallback(() => {
    cancel()
    setPreview(null)
    setError('')
    setBusy(false)
  }, [cancel])
  usePrivateView(clear, cancel)

  // 用户关闭自动刷新时，只在结果可见期间核对运行状态。沿用外壳已有的自动锁定检查。
  const check = !!preview && !normalizeDashboard(state.dashboard).refreshMs &&
    !(state.protection?.encrypted && state.protection.autoLockSecs > 0)
  useEffect(() => {
    if (!check) return
    let stopped = false
    let timer: number
    async function verify() {
      if (stopped || document.hidden) return
      await refresh()
      if (!stopped) timer = window.setTimeout(verify, 1000)
    }
    timer = window.setTimeout(verify, 1000)
    return () => { stopped = true; window.clearTimeout(timer) }
  }, [check, refresh])

  async function read() {
    if (document.hidden || pending.current) return
    const task = new AbortController()
    pending.current = task
    setBusy(true)
    setError('')
    setPreview(null)
    const reply = await postCommand<unknown>({ command: 'resource-preview', ...ids }, task.signal)
    if (task.signal.aborted) return
    await refresh()
    if (task.signal.aborted || document.hidden) return
    const data = reply.ok ? resourcePreview(reply.data, ids) : null
    pending.current = null
    setBusy(false)
    if (data) setPreview(data)
    else setError(reply.error || 'unavailable')
  }

  return <>
    <div className='flex flex-wrap items-center gap-2'>
      <Button type='button' size='sm' disabled={busy} onClick={() => void read()}>
        {busy ? (zh ? '读取中…' : 'Reading…') : (zh ? '预览资源用量' : 'Preview resource usage')}
      </Button>
      {busy || preview || error ? (
        <Button type='button' variant='outline' size='sm' onClick={clear}>
          {busy ? (zh ? '取消' : 'Cancel') : (zh ? '清除预览' : 'Clear preview')}
        </Button>
      ) : null}
      {preview ? <Badge variant='secondary'>{requestCount(zh, preview.requests)}</Badge> : null}
    </div>
    {error ? <p role='alert' className='text-sm text-destructive'>
      {error === 'busy' ? (zh ? '正在处理其他请求，请稍后重试。' : 'Other requests are in progress. Try again shortly.')
        : (zh ? '尚未取得完整结果。请检查插件状态，等首帧出现后重试。' : 'Preview unavailable. Check the plugins and retry after the first Pulse reading.')}
    </p> : null}
    {preview ? <Details data={preview} zh={zh} /> : null}
  </>
}

function Details({ data, zh }: { data: ResourcePreview; zh: boolean }) {
  const { health: h, budget: b } = data
  const locale = zh ? 'zh-CN' : 'en'
  const absent = zh ? '未提供' : 'Unavailable'
  const count = (value: string) => value === 'absent' ? absent : value
  const memory = (kib: string) => pulseValue('memory.used.bytes', String(BigInt(kib) * 1024n))
  const cpu = b.cpu === 'measured' ? pulseValue('cpu.usage.ppm', b.cpu_used_ppm)
    : b.cpu === 'baseline' ? (zh ? '再次预览可比较' : 'Preview again to compare') : absent
  const reasons: Record<string, string> = zh
    ? { cpu: 'CPU', memory: '内存', queue: '队列', plugin: '插件积压' }
    : { cpu: 'CPU', memory: 'memory', queue: 'queue', plugin: 'plugin backlog' }
  const decision = b.action === 'pause' ? (zh ? '预计暂停 · ' : 'Would pause · ') + reasons[b.reason]
    : b.action === 'resume' ? (zh ? '预计恢复' : 'Would resume') : (zh ? '维持当前状态' : 'Would hold')
  const rows = [
    [zh ? '实测 / 缓存 / 其余指标' : 'Measured / cached / other', [h.measured, h.cached, h.unavailable].join(' / ')],
    [zh ? '整机内存使用率' : 'System memory usage', b.system_mem_ppm === 'absent' ? absent : pulseValue('memory.ppm', b.system_mem_ppm)],
    [zh ? '宿主 CPU / 限额' : 'Host CPU / limit', cpu + ' / ' + pulseValue('cpu.usage.ppm', b.cpu_ppm)],
    [zh ? '宿主驻留内存 / 限额' : 'Host RSS / limit', (b.rss === 'measured' ? memory(b.rss_kib) : absent) + ' / ' + memory(b.mem_kib)],
    [zh ? '故障 / 排队 / 丢失及过滤' : 'Faults / queued / lost and filtered', [h.faults, count(h.queues), count(h.loss)].join(' / ')],
    [zh ? '按当前限额预估' : 'Budget preview', decision],
  ]
  return <div className='flex flex-col gap-3'>
    <div className='flex flex-wrap gap-2 text-xs text-muted-foreground' role='status'>
      <span>{zh ? 'Pulse 采样' : 'Pulse sample'} #{data.sequence} · {eventTime(data.sampledNs, locale)}</span>
      <span>{zh ? '诊断时间' : 'Checked'} · {eventTime(data.checkedNs, locale)}</span>
    </div>
    <dl className='grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3'>
      {rows.map(([label, value]) => <div className='min-w-0' key={label}>
        <dt className='text-xs text-muted-foreground'>{label}</dt>
        <dd className='ws-num wrap-anywhere text-sm font-semibold'>{value}</dd>
      </div>)}
    </dl>
    <p className='text-xs text-muted-foreground'>{zh
      ? 'CPU 按一个逻辑核为 100% 计算。宿主用量仅包括当前进程。缓存温度沿用上次测量。'
      : '100% CPU equals one logical core. Host usage covers the current process only. Cached temperatures keep the last measurement.'}</p>
  </div>
}
