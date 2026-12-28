import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { postCommand } from './api'
import { eventTime } from './history-query'
import { Copy, Check } from 'lucide-react'
import { Alert, AlertDescription } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { copyFor, resolveLanguage } from './copy'
import { ProfessionalNetworkTopology, StructuredDataView, type TopoNodeInfo } from './data-viz'
import { useHost } from './shell'
import { usePluginQuery } from './telemetry-page'

type ObservedApp = {
  name?: string
  pids?: number[]
  flows?: number
  outbound?: number
  inbound?: number
  listening?: number
  transports?: string[]
  ifaces?: string[]
  remotes?: string[]
}

function classifyEndpoint(remote: string): 'loopback' | 'lan' | 'public' {
  const host = remote.replace(/^\[/, '').split(']')[0].split(':')[0].trim().toLowerCase()
  if (host === '127.0.0.1' || host === '::1' || host === 'localhost' || host === '0.0.0.0' || host === '::') {
    return 'loopback'
  }
  if (
    host.startsWith('10.') ||
    host.startsWith('192.168.') ||
    host.startsWith('169.254.') ||
    /^172\.(1[6-9]|2\d|3[01])\./.test(host) ||
    host.startsWith('fe80:') ||
    host.startsWith('fc') ||
    host.startsWith('fd')
  ) {
    return 'lan'
  }
  return 'public'
}

const observe = { command: 'net-query', capability: 'net.observe' }

type CounterReply = {
  ok: boolean
  pid: number
  state: 'saved' | 'pending' | 'failed'
  since: string | null
  observations: string
}

function NetworkCounters({ pid, zh, snapshot, busy, cardKind }: {
  pid: number
  zh: boolean
  snapshot?: Record<string, unknown>
  busy: boolean
  cardKind: 'light' | 'dark'
}) {
  const [status, setStatus] = useState<CounterReply>()
  const [error, setError] = useState(false)
  const [saving, setSaving] = useState(false)
  const pending = useRef<AbortController | null>(null)
  const read = useCallback(async (save = false) => {
    if (document.hidden) return
    pending.current?.abort()
    const request = new AbortController()
    pending.current = request
    setSaving(save)
    const send = (command: string) => postCommand<CounterReply>({ command, pid }, request.signal)
    let reply = await send(save ? 'net-save-stats' : 'net-stats-status')
    if (request.signal.aborted) return
    const valid = () => reply.ok && reply.data?.ok && reply.data.pid === pid
    // 一次性核实失败后仍在内存中的尾部，禁止循环重试写入。
    const missed = save && !valid()
    if (missed) reply = await send('net-stats-status')
    if (request.signal.aborted) return
    pending.current = null
    setSaving(false)
    setError(!valid() || (missed && reply.data.state === 'pending'))
    setStatus(valid() ? reply.data : undefined)
  }, [pid])

  useEffect(() => {
    if (!busy) void read()
    function visibility() {
      if (document.hidden) {
        pending.current?.abort()
        pending.current = null
        setSaving(false)
        setStatus(undefined)
      } else if (!busy) void read()
    }
    document.addEventListener('visibilitychange', visibility)
    return () => {
      document.removeEventListener('visibilitychange', visibility)
      pending.current?.abort()
      pending.current = null
    }
  }, [read, snapshot, busy])

  useEffect(() => {
    if (busy || saving || status?.state !== 'pending' || !status.since) return
    const due = Number(BigInt(status.since) / 1_000_000n) + 300_000
    const delay = Math.max(0, Math.min(300_000, due - Date.now()))
    const timer = window.setTimeout(() => { if (!pending.current) void read() }, delay + 500)
    return () => window.clearTimeout(timer)
  }, [read, busy, saving, status?.state, status?.since])

  const failed = status?.state === 'failed'
  const text = error ? (zh ? '无法确认保存状态' : 'Save status unavailable')
    : saving ? (zh ? '正在保存…' : 'Saving…')
    : failed ? (zh ? '保存失败，计数仍在内存中' : 'Save failed. Counts remain in memory.')
    : status?.state === 'pending' ? (zh ? '待保存' : 'Pending')
    : status?.state === 'saved' ? (zh ? '已保存' : 'Saved')
    : (zh ? '正在查询…' : 'Checking…')
  return (
    <div className='ws-page-head glass ws-card-glass' data-kind={cardKind}>
      <div className='min-w-0'>
        <div className='flex flex-wrap items-center gap-2'>
          <h2 className='text-sm font-semibold'>{zh ? '网络累计计数' : 'Network counters'}</h2>
          <Badge role='status' variant={failed || error ? 'destructive' : 'secondary'}>{text}</Badge>
          {status && <span className='text-xs ws-num'>{zh ? '累计观测' : 'Observations'} {status.observations}</span>}
        </div>
        <p className='mt-1 text-xs text-muted-foreground'>
          {zh ? '仅保存汇总计数和策略，不含地址、连接明细或包内容。通常每 5 分钟保存，异常退出可能丢失待存计数。'
            : 'Only totals and settings are saved. No addresses, individual connections or packet data. Normally saved every 5 minutes. A crash can lose pending counts.'}
        </p>
        {status?.since && <p className='mt-1 text-xs break-words'>
          {zh ? '最早待存时间' : 'Pending since'} {eventTime(status.since, zh ? 'zh-CN' : 'en')}
        </p>}
        {(failed || error) && <p role='alert' className='mt-1 text-xs text-destructive'>
          {zh ? '请检查工作区连接、可用空间和写入权限，刷新状态后重试。' : 'Check workspace access, free space and write permissions, then refresh and retry.'}
        </p>}
      </div>
      <div className='flex flex-wrap gap-2'>
        <Button type='button' size='sm' variant='outline' disabled={saving || busy} onClick={() => void read()}>
          {zh ? '刷新状态' : 'Refresh status'}
        </Button>
        <Button type='button' size='sm' disabled={saving || busy || !status} onClick={() => void read(true)}>
          {zh ? '立即保存' : 'Save now'}
        </Button>
      </div>
    </div>
  )
}

export function NetworkPage() {
  const state = useHost()
  const provider = state.plugins.find((item) => item.id === 'strata.net')
  // Revoke the entire view together, including the inspector and manual query results.
  const identity = JSON.stringify([
    state.user, state.storage, state.selectedRoot, state.protection, state.onboarding.scope,
    state.onboarding.optedIn.includes('strata.net'), state.run, state.paused,
    provider?.pid, provider?.phase, provider?.enabled, provider?.pending,
  ])
  return <NetworkSession key={identity} />
}

function NetworkSession() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const { plugin, result, notice, failed, running, busy, query } = usePluginQuery('strata.net', observe)
  const [activeCap, setActiveCap] = useState<'net.observe' | 'net.topology' | 'net.policy' | 'net.discover'>('net.observe')
  const [selectedNode, setSelectedNode] = useState<TopoNodeInfo | null>(null)
  const [cachedObserve, setCachedObserve] = useState<Record<string, unknown> | undefined>(undefined)
  const [netFilter, setNetFilter] = useState<'all' | 'public' | 'outbound' | 'listening'>('all')
  const [netQuery, setNetQuery] = useState('')
  const [copiedId, setCopiedId] = useState<string | null>(null)

  useEffect(() => {
    if (result && (Array.isArray(result.apps) || typeof result.flows === 'number')) {
      setCachedObserve(result)
    }
  }, [result])

  const topoResult = result && Array.isArray(result.apps) ? result : cachedObserve ?? result
  const flows = typeof topoResult?.flows === 'number' ? topoResult.flows : null
  const captureState =
    typeof result?.policy === 'string'
      ? result.policy
      : typeof topoResult?.policy === 'string'
        ? topoResult.policy
        : typeof topoResult?.capture_state === 'string'
          ? topoResult.capture_state
          : null
  const observedApps = useMemo(
    () => (Array.isArray(topoResult?.apps) ? (topoResult.apps as ObservedApp[]) : []),
    [topoResult],
  )

  const filteredNetApps = useMemo(() => {
    const q = netQuery.trim().toLowerCase()
    return observedApps.filter((app) => {
      const remotes = app.remotes ?? []
      const hasPublic = remotes.some((r) => classifyEndpoint(r) === 'public')
      if (netFilter === 'public' && !hasPublic) return false
      if (netFilter === 'outbound' && (app.outbound ?? 0) === 0) return false
      if (netFilter === 'listening' && (app.listening ?? 0) === 0) return false
      if (q) {
        const hay = `${app.name ?? ''} ${(app.pids ?? []).join(' ')} ${remotes.join(' ')} ${(app.transports ?? []).join(' ')}`.toLowerCase()
        return hay.includes(q)
      }
      return true
    })
  }, [observedApps, netFilter, netQuery])

  const publicAppCount = useMemo(
    () => observedApps.filter((a) => (a.remotes ?? []).some((r) => classifyEndpoint(r) === 'public')).length,
    [observedApps],
  )

  const copyTuple = (id: string, text: string) => {
    void navigator.clipboard?.writeText(text)
    setCopiedId(id)
    window.setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1500)
  }

  const runCap = (cap: 'net.observe' | 'net.topology' | 'net.policy' | 'net.discover') => {
    setActiveCap(cap)
    query({ command: 'net-query', capability: cap })
  }

  return (
    <section className='flex flex-col gap-3'>
      {/* Compact Page Header Strip */}
      <div className='ws-page-head glass ws-card-glass' data-kind={cardKind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>{copy.networkTitle}</h1>
            <Badge variant={running ? 'default' : 'secondary'}>{plugin?.phase ?? 'stopped'}</Badge>
            <Badge variant='outline'>{plugin?.availability ?? 'not_observed'}</Badge>
            {flows !== null ? <span className='ws-badge-green'>{flows} {zh ? '条活跃流' : 'active flows'}</span> : null}
            {observedApps.length > 0 ? (
              <span className='ws-badge-blue'>{observedApps.length} {zh ? '个电脑应用' : 'local apps'}</span>
            ) : null}
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>
            {copy.activityScopeTitle}: {state.onboarding.scope.interfaces.join(', ') || copy.none} · {copy.networkBody}
          </p>
        </div>
        <div className='flex min-w-0 max-w-full flex-wrap items-center gap-1.5'>
          <Button type='button' size='sm' variant={activeCap === 'net.observe' ? 'default' : 'outline'} disabled={!running || busy} onClick={() => runCap('net.observe')}>
            {copy.networkObserve}
          </Button>
          <Button type='button' size='sm' variant={activeCap === 'net.topology' ? 'default' : 'outline'} disabled={!running || busy} onClick={() => runCap('net.topology')}>
            {copy.networkTopology}
          </Button>
          <Button type='button' size='sm' variant={activeCap === 'net.policy' ? 'default' : 'outline'} disabled={!running || busy} onClick={() => runCap('net.policy')}>
            {copy.networkPolicy}
          </Button>
          <Button type='button' size='sm' variant={activeCap === 'net.discover' ? 'default' : 'outline'} disabled={!running || busy} onClick={() => runCap('net.discover')}>
            {copy.networkDiscover}
          </Button>
        </div>
      </div>

      {running && plugin?.pid != null && (
        <NetworkCounters pid={plugin.pid} zh={zh} cardKind={cardKind} snapshot={result} busy={busy} />
      )}

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.networkIdleHint}</AlertDescription>
        </Alert>
      )}
      {notice ? (
        <Alert variant={failed ? 'destructive' : 'default'}>
          <AlertDescription>{notice}</AlertDescription>
        </Alert>
      ) : null}

      {/* Professional 3D / 4-Layer Per-Application Topology + Always-On Side Inspector */}
      <div className='ws-grid-net'>
        <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
          <CardHeader className='pb-0'>
            <CardTitle className='text-base'>{zh ? '电脑具体应用 3D/2D 实时网络拓扑图' : 'Per-Application 3D/2D Network Topology'}</CardTitle>
            <CardDescription className='text-xs'>
              {zh
                ? 'L1 呈现本机各个联网应用程序（按实时进程归因）→ L2 授权网卡/路由/ARP → L3 活跃流表与有界内存环 → L4 策略与导出边界；点击任意节点查看详情'
                : 'L1 Observed Computer Applications → L2 Scoped NICs/Routes/ARP → L3 Flow Ledger/RAM Ring → L4 Policy & Export Gates'}
            </CardDescription>
          </CardHeader>
          <CardContent>
            <ProfessionalNetworkTopology
              interfaces={state.onboarding.scope.interfaces}
              processes={state.onboarding.scope.processes}
              software={state.onboarding.scope.software}
              activeApps={state.plugins
                .filter((p) => p.phase === 'running' || p.pid != null)
                .map((p) => ({ name: p.name, id: p.id, pid: p.pid ?? null }))}
              flows={flows}
              captureState={captureState}
              result={topoResult}
              running={running}
              zh={zh}
              selectedId={selectedNode?.id ?? 'flow-ledger'}
              onSelectNode={setSelectedNode}
            />
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
          <CardHeader className='pb-0'>
            <div className='flex items-center justify-between gap-2'>
              <CardTitle className='text-base'>{selectedNode?.title ?? (zh ? '拓扑节点深度分析' : 'Node Deep Inspector')}</CardTitle>
              {selectedNode ? <span className='ws-badge-blue'>{selectedNode.status}</span> : null}
            </div>
            <CardDescription className='text-xs'>
              {selectedNode
                ? `${selectedNode.layer} · ${selectedNode.role}`
                : zh ? '点击左侧任意应用或链路节点查看进程 PID、远端地址与安全边界' : 'Click any app or network node to inspect PIDs, remotes & boundaries'}
            </CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-2.5 text-xs'>
            {selectedNode ? (
              <>
                <p className='text-muted-foreground leading-relaxed'>{selectedNode.detail}</p>
                <div className='flex flex-col gap-1.5'>
                  {selectedNode.metrics.map(([k, v]) => (
                    <div key={k} className='ws-sub-pill p-2'>
                      <span className='text-[10px] text-muted-foreground'>{k}</span>
                      <strong className='ws-mono text-xs break-all'>{v}</strong>
                    </div>
                  ))}
                </div>
              </>
            ) : (
              <div className='flex flex-col gap-2'>
                <div className='ws-sub-pill p-2.5'>
                  <span className='text-[10px] text-muted-foreground'>{zh ? '当前活跃流' : 'Active Flows'}</span>
                  <strong className='text-base ws-num' style={{ color: '#10b981' }}>{flows ?? '—'}</strong>
                </div>
                <div className='ws-sub-pill p-2.5'>
                  <span className='text-[10px] text-muted-foreground'>{zh ? '已归因本机应用数' : 'Observed Local Apps'}</span>
                  <strong className='text-base ws-num' style={{ color: '#2563eb' }}>{observedApps.length}</strong>
                </div>
                <div className='ws-sub-pill p-2.5'>
                  <span className='text-[10px] text-muted-foreground'>{zh ? '抓包留存策略' : 'Capture Policy'}</span>
                  <strong className='ws-mono text-xs'>{captureState ?? 'memory_only'}</strong>
                </div>
                <div className='ws-sub-pill p-2.5'>
                  <span className='text-[10px] text-muted-foreground'>{zh ? '授权监控网卡' : 'Scoped NICs'}</span>
                  <strong className='ws-mono text-xs break-all'>{state.onboarding.scope.interfaces.join(', ') || copy.none}</strong>
                </div>
              </div>
            )}
          </CardContent>
        </Card>
      </div>

      {/* Per-Application Breakdown Grid (Cybersecurity Auditor Filters + Endpoint Scope Classification) */}
      {observedApps.length > 0 ? (
        <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
          <CardHeader className='pb-0'>
            <div className='flex flex-wrap items-center justify-between gap-2'>
              <div>
                <CardTitle className='text-base'>{zh ? '按电脑应用程序分类的活跃网络连接与外联审计' : 'Active Network Connections & Egress Audit by Application'}</CardTitle>
                <CardDescription className='text-xs'>
                  {zh ? '自动区分公网外联、局域网 LAN 与本机回环；支持按安全审计关注点筛选并一键复制取证五元组' : 'Classifies public egress, LAN & loopback endpoints with auditor filters and one-click forensic copy'}
                </CardDescription>
              </div>
              <div className='flex flex-wrap items-center gap-1.5'>
                <span className='ws-badge-blue'>{filteredNetApps.length} / {observedApps.length} {zh ? '个应用' : 'apps'}</span>
                {publicAppCount > 0 ? (
                  <span className='ws-badge-red'>{publicAppCount} {zh ? '个公网外联' : 'public egress'}</span>
                ) : null}
              </div>
            </div>
            <div className='flex flex-wrap items-center gap-2 pt-2'>
              <Input
                className='max-w-xs h-8 text-xs'
                value={netQuery}
                onChange={(e) => setNetQuery(e.target.value)}
                placeholder={zh ? '搜索应用 / PID / 远端 IP:端口 / 协议...' : 'Search app / PID / remote IP:port / proto...'}
              />
              <div className='ws-seg'>
                {(
                  [
                    ['all', zh ? '全部' : 'All'],
                    ['public', zh ? '公网外联' : 'Public Egress'],
                    ['outbound', zh ? '出站' : 'Outbound'],
                    ['listening', zh ? '监听端口' : 'Listening'],
                  ] as const
                ).map(([key, label]) => (
                  <button
                    key={key}
                    type='button'
                    className={`ws-seg-btn${netFilter === key ? ' active' : ''}`}
                    onClick={() => setNetFilter(key)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
          </CardHeader>
          <CardContent className='grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4'>
            {filteredNetApps.map((app, idx) => {
              const name = app.name ?? `App #${idx + 1}`
              const appId = `pc-app-${idx}-${name.replace(/[^a-zA-Z0-9_-]/g, '_')}`
              const totalFlows = app.flows ?? 0
              const remotes = app.remotes ?? []
              const publicRemotes = remotes.filter((r) => classifyEndpoint(r) === 'public')
              const lanRemotes = remotes.filter((r) => classifyEndpoint(r) === 'lan')
              const pct = flows && flows > 0 ? Math.max(4, Math.min(100, Math.round((totalFlows / flows) * 100))) : 25
              const forensicLine = `${name} | PIDs:${(app.pids ?? []).join(',')} | Out:${app.outbound ?? 0} In:${app.inbound ?? 0} Lst:${app.listening ?? 0} | Proto:${(app.transports ?? []).join('/')} | Remotes:${remotes.join(', ')}`
              return (
                <div
                  key={appId}
                  role='button'
                  tabIndex={0}
                  className='ws-sub-pill p-3 gap-1.5 text-left hover:border-primary/60 transition-colors cursor-pointer'
                  onClick={() =>
                    setSelectedNode({
                      id: appId,
                      layer: zh ? 'L1 电脑具体应用层' : 'L1 Computer Applications',
                      title: name,
                      sub: `${totalFlows} ${zh ? '条流' : 'flows'}`,
                      role: zh ? '本机联网应用进程' : 'Observed Local Application',
                      color: publicRemotes.length > 0 ? '#ef4444' : '#2563eb',
                      status: publicRemotes.length > 0 ? (zh ? '含公网外联' : 'Public Egress') : `${totalFlows} ${zh ? '条流' : 'flows'}`,
                      metrics: [
                        [zh ? '本机应用程序' : 'Application', name],
                        [zh ? '关联 PID' : 'PIDs', (app.pids ?? []).join(', ') || '—'],
                        [zh ? '连接方向' : 'Direction', `${zh ? '出站' : 'Out'} ${app.outbound ?? 0} · ${zh ? '入站' : 'In'} ${app.inbound ?? 0} · ${zh ? '监听' : 'Listen'} ${app.listening ?? 0}`],
                        [zh ? '协议' : 'Protocols', (app.transports ?? []).join(' / ').toUpperCase() || '—'],
                        [zh ? '远端分级' : 'Endpoint Scope', `${zh ? '公网' : 'Public'} ${publicRemotes.length} · LAN ${lanRemotes.length} · ${zh ? '回环' : 'Local'} ${Math.max(0, remotes.length - publicRemotes.length - lanRemotes.length)}`],
                        [zh ? '远端目标' : 'Remotes', remotes.join(' · ') || '—'],
                      ],
                      detail: zh
                        ? `本机真实应用程序 ${name} 当前观测到 ${totalFlows} 条活跃流（公网外联 ${publicRemotes.length} 条），所有归因只读完成。`
                        : `Local application ${name} with ${totalFlows} observed active flow(s) (${publicRemotes.length} public egress).`,
                    })
                  }
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') e.currentTarget.click()
                  }}
                >
                  <div className='flex items-center justify-between gap-1.5 w-full'>
                    <strong className='ws-mono text-xs truncate' title={name}>{name}</strong>
                    <div className='flex items-center gap-1 shrink-0'>
                      {publicRemotes.length > 0 ? (
                        <span className='ws-badge-red text-[10px]'>{zh ? '公网' : 'EXT'}</span>
                      ) : lanRemotes.length > 0 ? (
                        <span className='ws-badge-blue text-[10px]'>LAN</span>
                      ) : null}
                      <span className='ws-badge-green'>{totalFlows} {zh ? '流' : 'fl'}</span>
                    </div>
                  </div>
                  <div className='flex flex-wrap items-center justify-between gap-1 text-[10.5px] text-muted-foreground w-full'>
                    <span>
                      {zh ? '出' : 'Out'} {app.outbound ?? 0} · {zh ? '入' : 'In'} {app.inbound ?? 0} · {zh ? '听' : 'Lst'} {app.listening ?? 0}
                    </span>
                    <button
                      type='button'
                      className='inline-flex items-center gap-0.5 text-[10px] hover:text-foreground'
                      title={zh ? '复制网络取证摘要' : 'Copy forensic summary'}
                      onClick={(e) => {
                        e.stopPropagation()
                        copyTuple(appId, forensicLine)
                      }}
                    >
                      {copiedId === appId ? <Check className='size-3 text-emerald-500' /> : <Copy className='size-3' />}
                    </button>
                  </div>
                  <div className='ws-anim-bar' style={{ height: 5 }}>
                    <div
                      className='ws-anim-bar-fill'
                      style={{
                        width: `${pct}%`,
                        background:
                          publicRemotes.length > 0
                            ? 'linear-gradient(90deg,#f59e0b,#ef4444)'
                            : 'linear-gradient(90deg,#2563eb,#10b981)',
                      }}
                    />
                  </div>
                  <div className='ws-mono text-[10px] text-muted-foreground truncate w-full'>
                    {remotes.length > 0 ? remotes[0] : (app.ifaces?.[0] ?? 'Local')}
                  </div>
                </div>
              )
            })}
          </CardContent>
        </Card>
      ) : null}

      {/* Visualized Query Result Panel (Zero Raw JSON Dump!) */}
      {result ? (
        <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
          <CardHeader className='pb-0'>
            <div className='flex items-center justify-between gap-2'>
              <CardTitle className='text-base'>
                {activeCap === 'net.observe'
                  ? zh ? '网络快照与抽样连接明细可视化' : 'Network Snapshot & Sampled Flows'
                  : activeCap === 'net.topology'
                    ? zh ? '系统路由、ARP 与代理拓扑明细' : 'Routes, ARP & Proxy Topology'
                    : activeCap === 'net.policy'
                      ? zh ? '抓包留存与内存边界策略' : 'Capture Retention & Memory Policy'
                      : zh ? '局域网发现状态与审计' : 'LAN Discovery Audit'}
              </CardTitle>
              <span className='ws-badge-blue ws-mono'>{activeCap}</span>
            </div>
          </CardHeader>
          <CardContent>
            <StructuredDataView data={result} zh={zh} />
          </CardContent>
        </Card>
      ) : null}
    </section>
  )
}
