import { useEffect, useState } from 'react'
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

const observe = { command: 'net-query', capability: 'net.observe' }

export function NetworkPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const { plugin, result, notice, failed, running, busy, query } = usePluginQuery('strata.net', observe)
  const [activeCap, setActiveCap] = useState<'net.observe' | 'net.topology' | 'net.policy' | 'net.discover'>('net.observe')
  const [selectedNode, setSelectedNode] = useState<TopoNodeInfo | null>(null)
  const [cachedObserve, setCachedObserve] = useState<Record<string, unknown> | undefined>(undefined)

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
  const observedApps = Array.isArray(topoResult?.apps) ? (topoResult.apps as ObservedApp[]) : []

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
        <div className='flex flex-wrap items-center gap-1.5 shrink-0'>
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

      {/* Per-Application Breakdown Grid (Click to inspect any real computer app) */}
      {observedApps.length > 0 ? (
        <Card className='glass ws-card-glass py-4 gap-3' data-kind={cardKind}>
          <CardHeader className='pb-0'>
            <div className='flex items-center justify-between gap-2'>
              <CardTitle className='text-base'>{zh ? '按电脑应用程序分类的活跃网络连接' : 'Active Network Connections by Application'}</CardTitle>
              <span className='ws-badge-blue'>{observedApps.length} {zh ? '个应用' : 'apps'}</span>
            </div>
            <CardDescription className='text-xs'>
              {zh ? '由 StrataNet 实时采集并按进程名聚合，包含各应用的出站/入站/监听连接与远端端点' : 'Aggregated read-only by process name with outbound, inbound, listening counts and remote endpoints'}
            </CardDescription>
          </CardHeader>
          <CardContent className='grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4'>
            {observedApps.map((app, idx) => {
              const name = app.name ?? `App #${idx + 1}`
              const appId = `pc-app-${idx}-${name.replace(/[^a-zA-Z0-9_-]/g, '_')}`
              const totalFlows = app.flows ?? 0
              const pct = flows && flows > 0 ? Math.max(4, Math.min(100, Math.round((totalFlows / flows) * 100))) : 25
              return (
                <button
                  key={appId}
                  type='button'
                  className='ws-sub-pill p-3 gap-1.5 text-left hover:border-primary/60 transition-colors'
                  onClick={() =>
                    setSelectedNode({
                      id: appId,
                      layer: zh ? 'L1 电脑具体应用层' : 'L1 Computer Applications',
                      title: name,
                      sub: `${totalFlows} ${zh ? '条流' : 'flows'}`,
                      role: zh ? '本机联网应用进程' : 'Observed Local Application',
                      color: '#2563eb',
                      status: `${totalFlows} ${zh ? '条流' : 'flows'}`,
                      metrics: [
                        [zh ? '本机应用程序' : 'Application', name],
                        [zh ? '关联 PID' : 'PIDs', (app.pids ?? []).join(', ') || '—'],
                        [zh ? '连接方向' : 'Direction', `${zh ? '出站' : 'Out'} ${app.outbound ?? 0} · ${zh ? '入站' : 'In'} ${app.inbound ?? 0} · ${zh ? '监听' : 'Listen'} ${app.listening ?? 0}`],
                        [zh ? '协议' : 'Protocols', (app.transports ?? []).join(' / ').toUpperCase() || '—'],
                        [zh ? '远端目标' : 'Remotes', (app.remotes ?? []).join(' · ') || '—'],
                      ],
                      detail: zh
                        ? `本机真实应用程序 ${name} 当前观测到 ${totalFlows} 条活跃流，所有归因只读完成。`
                        : `Local application ${name} with ${totalFlows} observed active flow(s).`,
                    })
                  }
                >
                  <div className='flex items-center justify-between gap-2 w-full'>
                    <strong className='ws-mono text-xs truncate' title={name}>{name}</strong>
                    <span className='ws-badge-green shrink-0'>{totalFlows} {zh ? '流' : 'fl'}</span>
                  </div>
                  <div className='flex flex-wrap gap-1.5 text-[10.5px] text-muted-foreground'>
                    <span>{zh ? '出' : 'Out'} {app.outbound ?? 0}</span>
                    <span>·</span>
                    <span>{zh ? '入' : 'In'} {app.inbound ?? 0}</span>
                    <span>·</span>
                    <span>{zh ? '听' : 'Lst'} {app.listening ?? 0}</span>
                  </div>
                  <div className='ws-anim-bar' style={{ height: 5 }}>
                    <div className='ws-anim-bar-fill' style={{ width: `${pct}%`, background: 'linear-gradient(90deg,#2563eb,#10b981)' }} />
                  </div>
                  <div className='ws-mono text-[10px] text-muted-foreground truncate w-full'>
                    {app.remotes && app.remotes.length > 0 ? app.remotes[0] : (app.ifaces?.[0] ?? 'Local')}
                  </div>
                </button>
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
