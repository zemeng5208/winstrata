import { Link, useRouterState } from '@tanstack/react-router'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '../vendor/shadcn-admin/src/components/ui/card'
import { formatBytes, normalizeDashboard, normalizeUiStyle, postCommand } from './api'
import { requestCount } from './copy'
import {
  diskPreview,
  type DiskIds,
  type DiskOsWrite,
  type DiskPreview,
  type DiskSmartWrite,
  type DiskWarnCode,
  type PulseStorageState,
} from './disk-query'
import { eventTime } from './history-query'
import { cardSurface, providerStep, useHost, usePrivateView, useRefreshState } from './shell'

export function DiskReading({ zh }: { zh: boolean }) {
  const state = useHost()
  const pathname = useRouterState({ select: (s) => s.location.pathname })
  const card = cardSurface(state.theme, normalizeUiStyle(state.uiStyle))
  const providers = ['strata.disk', 'strata.pulse'].map((id) => state.plugins.find((item) => item.id === id))
  const step = providerStep(
    state,
    providers,
    zh
      ? '在插件中心开启 StrataDisk 和 StrataPulse。查看详情可核对所需权限。'
      : 'Turn on StrataDisk and StrataPulse in Plugins. Open their details to check required permissions.',
  )
  const [sourcePid, pulsePid] = providers.map((p) => p?.pid)
  const navLinks = [
    ['/disks', zh ? '磁盘与健康' : 'Disks & SMART'],
    ['/storage', zh ? '存储与清理' : 'Storage & Cleanup'],
    ['/telemetry', zh ? '遥测与预算' : 'Telemetry & Budget'],
  ].filter(([to]) => to !== pathname)

  return (
    <Card className={card.className} data-kind={card.kind}>
      <CardHeader>
        <div className='flex flex-wrap items-center justify-between gap-2'>
          <CardTitle>{zh ? '磁盘与存储共享预览' : 'Shared disk & storage preview'}</CardTitle>
          <div className='flex flex-wrap items-center gap-1.5'>
            {navLinks.map(([to, label]) => (
              <Button key={to} size='sm' variant='outline' asChild>
                <Link to={to}>{label}</Link>
              </Button>
            ))}
          </div>
        </div>
        <CardDescription>
          {zh
            ? '同页核对磁盘只读快照、Pulse 采集与存储阈值状态。预览不写磁盘，不修改存储告警，也不暴露清理提案编号。'
            : 'Inspect read-only disk telemetry, Pulse status and storage thresholds together. Preview writes nothing, leaves alerts unchanged and hides proposal IDs.'}
        </CardDescription>
      </CardHeader>
      <CardContent className='flex flex-col gap-3'>
        {step ? (
          <div className='flex flex-wrap items-center gap-2 text-sm'>
            <p className='text-muted-foreground'>{step[2]}</p>
            <Button size='sm' variant='outline' asChild><Link to={step[0]}>{step[1]}</Link></Button>
          </div>
        ) : sourcePid && pulsePid && sourcePid !== pulsePid ? (
          <Inspection
            key={JSON.stringify([
              state.user,
              state.storage,
              state.selectedRoot,
              state.onboarding.scope,
              sourcePid,
              pulsePid,
            ])}
            ids={{ sourcePid, pulsePid }}
            zh={zh}
          />
        ) : null}
      </CardContent>
    </Card>
  )
}

function Inspection({ ids, zh }: { ids: DiskIds; zh: boolean }) {
  const state = useHost()
  const refresh = useRefreshState()
  const pending = useRef<AbortController | null>(null)
  const [busy, setBusy] = useState(false)
  const [preview, setPreview] = useState<DiskPreview | null>(null)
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

  // 结果可见期间核对外部锁定与提供方退出；挂载时不发起任何自动请求。
  const refreshMs = normalizeDashboard(state.dashboard).refreshMs
  const check = !!preview && (
    refreshMs === 0 ||
    (!!state.protection?.encrypted && state.protection.autoLockSecs > 0 && refreshMs > 1000)
  )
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
    const reply = await postCommand<unknown>({ command: 'disk-preview', ...ids }, task.signal)
    if (task.signal.aborted) return
    await refresh()
    if (task.signal.aborted || document.hidden) return
    const data = reply.ok ? diskPreview(reply.data, ids) : null
    pending.current = null
    setBusy(false)
    if (data) setPreview(data)
    else setError(reply.error || 'unavailable')
  }

  return <>
    <div className='flex flex-wrap items-center gap-2'>
      <Button type='button' size='sm' disabled={busy} onClick={() => void read()}>
        {busy ? (zh ? '读取中…' : 'Reading…') : (zh ? '预览磁盘与存储状态' : 'Preview disk & storage status')}
      </Button>
      {busy || preview || error ? (
        <Button type='button' variant='outline' size='sm' onClick={clear}>
          {busy ? (zh ? '取消' : 'Cancel') : (zh ? '清除预览' : 'Clear preview')}
        </Button>
      ) : null}
      {preview ? <Badge variant='secondary'>{requestCount(zh, preview.requests)}</Badge> : null}
    </div>
    {error ? <p role='alert' className='text-sm text-destructive'>{errorText(error, zh)}</p> : null}
    {preview ? <Details data={preview} zh={zh} /> : null}
  </>
}

function errorText(code: string, zh: boolean): string {
  switch (code) {
    case 'busy':
      return zh ? '正在处理其他请求，请稍后重试。' : 'Other requests are in progress. Try again shortly.'
    case 'paused':
      return zh
        ? '磁盘或预算采集已暂停。请在插件中心或服务页恢复后再试。'
        : 'Disk or budget collection is paused. Resume collection in Plugins or Service and try again.'
    case 'forbidden':
      return zh
        ? '当前会话无权读取此预览。请确认保险库已解锁且 StrataDisk 与 StrataPulse 正在运行。'
        : 'Preview unavailable for the current session. Check that the vault is unlocked and StrataDisk and StrataPulse are running.'
    default:
      return zh
        ? '尚未取得完整结果。请检查 StrataDisk 与 StrataPulse 状态，等 Pulse 首帧出现后重试。'
        : 'Preview unavailable. Check StrataDisk and StrataPulse, then retry after the first Pulse reading.'
  }
}

function bytesDecimal(raw: string): string {
  return formatBytes(Number(raw))
}

function pulseStorageText(state: PulseStorageState, zh: boolean): string {
  const labels: Record<PulseStorageState, [string, string]> = {
    pending: ['等待首批', 'Pending'],
    saved: ['已保存', 'Saved'],
    live_only: ['仅实时', 'Live only'],
    failed: ['保存失败', 'Save failed'],
    gap: ['存在缺口', 'Gap recorded'],
    unknown: ['未知', 'Unknown'],
  }
  return labels[state][zh ? 0 : 1]
}

function warnCodeText(code: DiskWarnCode, zh: boolean): string {
  const labels: Record<DiskWarnCode, [string, string]> = {
    winstrata_logical_high: ['WinStrata 逻辑写入偏高', 'High WinStrata logical writes'],
    drive_critical: ['物理盘严重告警', 'Drive critical'],
    drive_warning: ['物理盘健康告警', 'Drive warning'],
    smart_predict_failure: ['SMART 预测故障', 'SMART predicted failure'],
    wear_high: ['介质磨损偏高', 'High media wear'],
    temp_high: ['硬盘温度偏高', 'High drive temperature'],
    volume_free_low: ['卷剩余空间偏低', 'Low volume free space'],
  }
  return labels[code][zh ? 0 : 1]
}

function osWriteText(entry: DiskOsWrite, zh: boolean): string {
  if (entry.state === 'ok' && entry.value !== null) return bytesDecimal(entry.value)
  if (entry.state === 'unsupported') return zh ? '不支持' : 'Unsupported'
  return zh ? '未提供（受限）' : 'Unavailable (restricted)'
}

function smartWriteText(entry: DiskSmartWrite, zh: boolean): string {
  if (entry.state === 'ok' && entry.value !== null) return bytesDecimal(entry.value)
  if (entry.state === 'cached' && entry.value !== null) {
    return bytesDecimal(entry.value) + (zh ? '（冷却缓存）' : ' (cached)')
  }
  if (entry.state === 'unsupported') return zh ? '不支持' : 'Unsupported'
  return zh ? '未提供（受限）' : 'Unavailable (restricted)'
}

function Details({ data, zh }: { data: DiskPreview; zh: boolean }) {
  const { disk: d, pulse: p, storage: s } = data
  const locale = zh ? 'zh-CN' : 'en'
  const absent = zh ? '未提供' : 'Unavailable'
  const volUsed = String(BigInt(d.volTotalBytes) - BigInt(d.volFreeBytes))
  const rows: [string, string][] = [
    [
      zh ? '物理盘 / 逻辑卷 · SMART 来源' : 'Drives / volumes · SMART source',
      `${d.drives} / ${d.volumes} · ${d.smartCached ? (zh ? '冷却缓存' : 'Cached') : (zh ? '本次读取' : 'Live')}`,
    ],
    [
      zh ? '卷已用 / 总容量（可用）' : 'Volume used / total (free)',
      `${bytesDecimal(volUsed)} / ${bytesDecimal(d.volTotalBytes)} (${zh ? '可用' : 'Free'} ${bytesDecimal(d.volFreeBytes)})`,
    ],
    [
      zh ? 'WinStrata 逻辑写 / Hybrid 占用' : 'WinStrata logical writes / Hybrid',
      `${bytesDecimal(d.wsLogicalBytes)} / ${bytesDecimal(d.hybridBytes)}${d.vaultLocked ? (zh ? ' · 保险库已锁' : ' · Vault locked') : ''}`,
    ],
    [zh ? 'OS 磁盘写入' : 'OS disk writes', osWriteText(d.osWrite, zh)],
    [zh ? 'SMART 累计写入' : 'SMART total writes', smartWriteText(d.smartWrite, zh)],
    [
      zh ? '最高温度 / 最高磨损' : 'Peak temperature / wear',
      `${d.maxTempC === null ? absent : `${d.maxTempC} °C`} / ${d.maxWearPct === null ? absent : `${d.maxWearPct}%`}`,
    ],
    [
      zh ? 'Pulse 实测 / 缓存 / 其余' : 'Pulse measured / cached / other',
      `${p.measured} / ${p.cached} / ${p.unavailable} · ${pulseStorageText(p.storage, zh)}`,
    ],
    [
      zh ? '采集存储用量 / 触发阈值' : 'Capture usage / armed threshold',
      `${bytesDecimal(s.captureUsageBytes)} / ${bytesDecimal(s.captureArmedBytes)}${s.capturePending ? (zh ? ' · 待确认' : ' · Pending') : ''}`,
    ],
    [
      zh ? '日志存储用量 / 触发阈值' : 'Saved-log usage / armed threshold',
      `${bytesDecimal(s.logsUsageBytes)} / ${bytesDecimal(s.logsArmedBytes)}${s.logsPending ? (zh ? ' · 待确认' : ' · Pending') : ''}`,
    ],
    [
      zh ? '存储警戒 / 清理提案' : 'Storage alert / cleanup proposal',
      `${s.pending ? (zh ? '待确认告警' : 'Alert pending') : (zh ? '阈值内' : 'Within thresholds')} · ${s.hasProposal ? (zh ? '存在待审核提案' : 'Proposal active') : (zh ? '无提案' : 'None')}`,
    ],
  ]

  return (
    <div className='flex flex-col gap-3'>
      <div className='flex flex-wrap gap-2 text-xs text-muted-foreground' role='status'>
        <span>{zh ? 'Disk 采样' : 'Disk sample'} #{data.diskSequence} · {eventTime(data.diskSampledNs, locale)}</span>
        <span>{zh ? 'Pulse 采样' : 'Pulse sample'} #{data.pulseSequence} · {eventTime(data.pulseSampledNs, locale)}</span>
        <span>{zh ? '核查时间' : 'Checked'} · {eventTime(data.checkedNs, locale)}</span>
      </div>
      <dl className='grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3'>
        {rows.map(([label, value]) => (
          <div className='min-w-0' key={label}>
            <dt className='text-xs text-muted-foreground'>{label}</dt>
            <dd className='ws-num wrap-anywhere text-sm font-semibold'>{value}</dd>
          </div>
        ))}
      </dl>
      <div className='flex flex-wrap items-center gap-1.5'>
        {d.warnCodes.length > 0 ? (
          d.warnCodes.map((code) => (
            <Badge key={code} variant='destructive'>{warnCodeText(code, zh)}</Badge>
          ))
        ) : (
          <Badge variant='outline'>{zh ? '无活动磁盘告警' : 'No active disk warnings'}</Badge>
        )}
      </div>
      <p className='text-xs text-muted-foreground'>
        {zh
          ? '预览结果仅来自只读快照，不写入 stats.json 或存储告警状态。无法读取或设备不支持的写入、温度与磨损读数均按实标注，不以 0 替代。'
          : 'Read-only snapshot only. Leaves stats.json and storage alert files unchanged. Restricted or unsupported write, temperature and wear fields stay marked honestly instead of zero.'}
      </p>
    </div>
  )
}
