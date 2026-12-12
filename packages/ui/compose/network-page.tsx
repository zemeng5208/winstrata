import { useState } from 'react'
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
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { NetworkTopologySvg } from './bento-widgets'
import { copyFor, resolveLanguage } from './copy'
import { useHost } from './shell'
import { usePluginQuery } from './telemetry-page'

const observe = { command: 'net-query', capability: 'net.observe' }

export function NetworkPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const { plugin, result, notice, failed, running, busy, query } = usePluginQuery('strata.net', observe)
  const [selectedNode, setSelectedNode] = useState<{
    id: string
    title: string
    role: string
    detail: string
  } | null>(null)

  const fields = result
    ? Object.entries(result).filter(([key, value]) => key !== 'enabled' && key !== 'ok' && typeof value !== 'object')
    : []
  const flows = typeof result?.flows === 'number' ? result.flows : null
  const captureState = typeof result?.capture === 'string' ? result.capture : null

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.networkTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.networkBody}</p>
        {running ? (
          <p className='text-sm text-muted-foreground'>
            {zh
              ? '进入此页时读取一次网络快照并更新本地汇总统计。需要最新数据时请手动刷新。'
              : 'Opening this page reads one network snapshot and updates local aggregate statistics. Refresh for the latest data.'}
          </p>
        ) : null}
      </div>

      <div className='flex flex-wrap items-center gap-2'>
        <Badge variant={running ? 'default' : 'secondary'}>
          {plugin?.phase ?? 'stopped'}
        </Badge>
        <Badge variant='outline'>{plugin?.availability ?? 'not_observed'}</Badge>
      </div>

      {running ? null : (
        <Alert>
          <AlertDescription>{copy.networkIdleHint}</AlertDescription>
        </Alert>
      )}

      {/* Left Flowing-Gradient Topology + Right Always-On Inspector */}
      <div className='grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,1.45fr)_minmax(260px,0.85fr)] items-start'>
        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>{zh ? '实时网络数据交换拓扑图' : 'Live Network Topology'}</CardTitle>
            <CardDescription>
              {copy.activityScopeTitle}: {state.onboarding.scope.interfaces.join(', ') || copy.none}
            </CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <NetworkTopologySvg
              interfaces={state.onboarding.scope.interfaces}
              flows={flows}
              captureState={captureState}
              running={running}
              zh={zh}
              onSelectNode={setSelectedNode}
            />
            <div className='flex flex-wrap gap-2'>
              <Button type='button' size='sm' disabled={!running || busy} onClick={() => query(observe)}>
                {copy.networkObserve}
              </Button>
              <Button
                type='button'
                size='sm'
                variant='outline'
                disabled={!running || busy}
                onClick={() => query({ command: 'net-query', capability: 'net.topology' })}
              >
                {copy.networkTopology}
              </Button>
              <Button
                type='button'
                size='sm'
                variant='outline'
                disabled={!running || busy}
                onClick={() => query({ command: 'net-query', capability: 'net.policy' })}
              >
                {copy.networkPolicy}
              </Button>
              <Button
                type='button'
                size='sm'
                variant='outline'
                disabled={!running || busy}
                onClick={() => query({ command: 'net-query', capability: 'net.discover' })}
              >
                {copy.networkDiscover}
              </Button>
            </div>
            {notice ? (
              <p role={failed ? 'alert' : 'status'} className={failed ? 'text-sm text-destructive' : 'text-sm'}>
                {notice}
              </p>
            ) : null}
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>{zh ? '拓扑节点深度分析' : 'Topology Node Inspector'}</CardTitle>
            <CardDescription>
              {selectedNode
                ? `${selectedNode.title} · ${selectedNode.role}`
                : zh ? '点击左侧拓扑任意节点查看详情' : 'Click any node in the topology to inspect'}
            </CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3 text-sm'>
            {selectedNode ? (
              <p className='text-xs text-muted-foreground leading-relaxed'>{selectedNode.detail}</p>
            ) : null}
            {fields.length > 0 ? (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{copy.telemetryKey}</TableHead>
                    <TableHead>{copy.telemetryValue}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {fields.map(([key, value]) => (
                    <TableRow key={key}>
                      <TableCell className='ws-mono text-xs'>{key}</TableCell>
                      <TableCell className='ws-mono text-xs'>{String(value)}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            ) : (
              <p className='text-xs text-muted-foreground'>{copy.unobserved}</p>
            )}
          </CardContent>
        </Card>
      </div>

      {result && (!fields.length || Object.values(result).some((value) => value && typeof value === 'object')) ? (
        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>{zh ? '结构化响应明细' : 'Structured Snapshot Payload'}</CardTitle>
          </CardHeader>
          <CardContent>
            <pre className='ws-pre ws-mono'>{JSON.stringify(result, null, 2)}</pre>
          </CardContent>
        </Card>
      ) : null}
    </section>
  )
}
