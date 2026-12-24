import { useCallback, useLayoutEffect, useRef, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { RefreshCw } from 'lucide-react'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import { Checkbox } from '../vendor/shadcn-admin/src/components/ui/checkbox'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '../vendor/shadcn-admin/src/components/ui/table'
import { postCommand } from './api'
import { copyFor, requestCount, resolveLanguage } from './copy'
import { compareSecurity, validSecuritySample, type SecurityItem, type SecuritySample } from './security-query'
import { useHost, usePrivateView, useRefreshState } from './shell'

const titles: Record<string, string> = {
  elevation: '安全插件的进程权限', 'defender-rtp': 'Defender 实时保护设置',
  'defender-tamper': 'Defender 防篡改注册表值', 'firewall-domain': '域网络防火墙',
  'firewall-private': '专用网络防火墙', 'firewall-public': '公用网络防火墙',
  'uac-enable-lua': '用户账户控制', 'lsa-protection': '本地安全机构保护与身份验证',
  'secure-boot': 'UEFI 安全启动', tpm: '可信平台模块设备', bitlocker: 'BitLocker 启动状态注册表值',
  'store-hklm-root': '本机根证书库', 'store-hklm-ca': '本机中间证书库',
  'store-hkcu-root': '当前用户根证书库', 'store-linux-certs': '系统证书目录',
}
const states: Record<string, [string, string]> = {
  inaccessible: ['无法读取', 'Unavailable'], unsupported: ['当前系统不支持', 'Unsupported'],
  enabled: ['已启用', 'Enabled'], disabled: ['已停用', 'Disabled'],
  ordinary: ['普通权限', 'Standard'], elevated: ['已提权', 'Elevated'],
  observed: ['已加载', 'Loaded'], present: ['已检测到', 'Present'], absent: ['未检测到', 'Not detected'],
  restricted: ['受限', 'Restricted'], readonly: ['只读属性', 'Read-only flag'],
  writable: ['未标只读', 'No read-only flag'],
}
const kinds = ['all', 'posture', 'policy', 'cert', 'acl', 'module'] as const
type Props = { securityPid: number; sourcePid: number | null; needsProcessScope: boolean }

export function SecurityReading({ securityPid, sourcePid, needsProcessScope }: Props) {
  const host = useHost()
  const refresh = useRefreshState()
  const copy = copyFor(host.language, host.systemLocale)
  const locale = resolveLanguage(host.language, host.systemLocale)
  const zh = locale === 'zh-CN'
  const [selected, setSelected] = useState<string[]>([])
  const [input, setInput] = useState('')
  const [expanded, setExpanded] = useState(false)
  const [boundSource, setBoundSource] = useState<number | null>(null)
  const modules = boundSource !== null
  const [latest, setLatest] = useState<SecuritySample | null>(null)
  const [previous, setPrevious] = useState<SecuritySample | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [filter, setFilter] = useState('')
  const [kind, setKind] = useState<typeof kinds[number]>('all')
  const [changed, setChanged] = useState(false)
  const pending = useRef<AbortController | null>(null)
  const cancel = useCallback(() => {
    pending.current?.abort()
    pending.current = null
  }, [])
  const discard = useCallback(() => {
    cancel()
    setLatest(null)
    setPrevious(null)
    setError('')
    setBusy(false)
    setFilter('')
    setKind('all')
    setChanged(false)
  }, [cancel])
  const reset = useCallback(() => {
    discard()
    setInput('')
    setSelected([])
    setBoundSource(null)
    setExpanded(false)
  }, [discard])
  usePrivateView(reset, cancel)
  // 在浏览器绘制前清空失效实例的数据。只查系统设置的读者不依赖 Process。
  useLayoutEffect(() => {
    if (boundSource !== null && boundSource !== sourcePid) reset()
  }, [boundSource, sourcePid, reset])

  function toggle(path: string) {
    if (busy || !path) return
    const checked = selected.includes(path)
    if (!checked && selected.length >= 4) return
    discard()
    setSelected(checked ? selected.filter((p) => p !== path) : [...selected, path])
  }

  async function inspect() {
    if (document.hidden || pending.current || (modules && sourcePid !== boundSource)) return
    const request = new AbortController()
    pending.current = request
    setBusy(true)
    setError('')
    const source = boundSource
    try {
      const reply = await postCommand<SecuritySample>({
        command: 'security-view', securityPid, sourcePid: source, paths: selected,
      }, request.signal)
      if (request.signal.aborted || document.hidden) return
      if (!reply.ok || !validSecuritySample(reply.data, securityPid, source, selected.length)) {
        setLatest(null)
        setPrevious(null)
        setError(reply.error ?? 'invalid_record')
      } else {
        setPrevious(latest)
        setLatest(reply.data)
      }
      setChanged(false)
      setKind('all')
      setFilter('')
      await refresh()
    } finally {
      if (pending.current === request) {
        pending.current = null
        setBusy(false)
      }
    }
  }

  const categories = zh ? ['全部', '系统', '策略', '证书', '文件属性', '加载文件']
    : ['All', 'System', 'Policy', 'Certificates', 'Attributes', 'Loaded files']
  const title = (row: SecurityItem) => {
    if (!zh) return row.title
    if (row.id === 'tpm' && latest?.source !== 'linux_reserve') return 'TPM 服务配置'
    return titles[row.id] ?? row.title
  }
  const state = (row: SecurityItem) => states[row.state]?.[zh ? 0 : 1] ?? row.state
  const time = (ns: string) => new Date(Number(BigInt(ns) / 1000000n)).toLocaleString(locale)
  const rows = latest ? compareSecurity(latest, previous) : []
  const query = filter.trim().toLocaleLowerCase()
  const visible = rows.filter(({ item, change }) =>
    (!changed || change) && (kind === 'all' || item.kind === kind) &&
    (!query || [title(item), state(item), item.title, item.detail].some((s) => s.toLocaleLowerCase().includes(query))))
  const changes = rows.filter((row) => row.change).length
  const manual = zh ? '本机文件或目录完整路径' : 'Full local file or folder path'
  const search = zh ? '筛选名称、状态或路径' : 'Filter by name, status or path'
  const typed = input.trim()
  const roots = host.onboarding.scope.roots
  const message = error === 'busy' || error === 'unavailable'
    ? zh ? '检查暂时繁忙，请稍后再试。' : 'The check is busy. Try again shortly.'
    : error === 'paused'
    ? zh ? '请在插件中心恢复采集，或关闭加载文件选项。' : 'Resume collection in Plugins or turn off loaded files.'
    : error === 'resource_limit'
    ? zh ? '结果过大，请减少所选路径或缩小监测范围。' : 'Select fewer paths or narrow the monitoring scope.'
    : zh ? '无法完成检查。请核对监测范围、路径和插件状态，再重新检查。'
      : 'Check the monitoring scope, selected paths and plugin status, then try again.'

  return (
    <>
      <div className='flex min-w-0 flex-wrap items-center gap-2'>
        <Button size='sm' disabled={busy} onClick={() => void inspect()}>
          <RefreshCw className='size-3.5' />
          {busy ? (zh ? '正在检查…' : 'Checking…')
            : latest ? (zh ? '重新检查并对比' : 'Check again and compare') : (zh ? '检查安全状况' : 'Check security status')}
        </Button>
        <Button size='sm' variant='outline' disabled={busy} aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
          {zh ? '选择文件或目录' : 'Choose files or folders'} · {selected.length}/4
        </Button>
        <Button size='sm' variant='ghost' disabled={!latest && !error && !busy && !selected.length && !input && !modules}
          onClick={reset}>{busy ? (zh ? '取消' : 'Cancel') : (zh ? '清空' : 'Clear')}</Button>
      </div>
      {expanded && (
        <div className='flex min-w-0 flex-col gap-2'>
          <p className='text-xs text-muted-foreground'>
            {zh ? '可选。仅检查监测范围内的属性，不读取文件内容。' : 'Optional. Inspect attributes within scope without reading file contents.'}
          </p>
          <form className='flex min-w-0 flex-wrap items-center gap-2' onSubmit={(e) => {
            e.preventDefault()
            if (typed && !busy && !selected.includes(typed) && selected.length < 4) {
              toggle(typed)
              setInput('')
            }
          }}>
            <Input className='min-w-0 flex-1' aria-label={manual} placeholder={manual} autoComplete='off'
              value={input} disabled={busy} onChange={(e) => setInput(e.target.value)} />
            <Button size='sm' type='submit' variant='outline' disabled={busy || !typed || selected.includes(typed) || selected.length >= 4}>
              {zh ? '添加路径' : 'Add path'}
            </Button>
          </form>
          <div className='max-h-44 min-w-0 overflow-auto rounded-lg border'>
            {[...selected, ...roots.filter((path) => !selected.includes(path))].map((path) => (
              <label key={path} className='flex min-w-0 items-center gap-2 border-b p-2 text-sm last:border-b-0'>
                <Checkbox checked={selected.includes(path)} disabled={busy || (!selected.includes(path) && selected.length >= 4)}
                  onCheckedChange={() => toggle(path)} />
                <span className='min-w-0 break-all'>{path}</span>
              </label>
            ))}
          </div>
        </div>
      )}
      <div className='flex min-w-0 flex-wrap items-center gap-2'>
        <label className='flex min-w-0 items-center gap-2 text-sm'>
          <Checkbox checked={modules} disabled={busy || sourcePid === null}
            onCheckedChange={(value) => { discard(); setBoundSource(value === true ? sourcePid : null) }} />
          {zh ? '包含范围内进程加载的文件' : 'Include files loaded by processes in scope'}
        </label>
        {sourcePid === null ? (
          <Link className='text-xs underline text-primary' to={needsProcessScope ? '/settings' : '/plugins'}>
            {needsProcessScope ? copy.watchProcesses : (zh ? '启用或恢复 StrataProcess' : 'Enable or resume StrataProcess')}
          </Link>
        ) : <Link className='text-xs underline text-primary' to='/settings'>{copy.pluginsScope}</Link>}
      </div>
      <p className='text-xs text-muted-foreground'>
        {zh ? '结果只在本页保留。切换页面或隐藏窗口时清空。系统项仅显示读到的配置，无法确认防护是否生效。'
          : 'Results clear when you leave or hide this page. System settings alone cannot confirm that protection is active.'}
        {modules && (zh ? ' 最多查看 32 条加载记录，文件和进程都须在监测范围内。'
          : ' Up to 32 loaded files. Both files and processes must be in scope.')}
      </p>
      {error && (
        <div role='alert' className='flex flex-wrap items-center gap-2 text-sm'>
          <span className='text-destructive'>{message}</span>
          <Link className='underline text-primary' to='/settings'>{copy.settings}</Link>
          <Link className='underline text-primary' to='/plugins'>{copy.plugins}</Link>
        </div>
      )}
      {latest && (
        <>
          <div className='flex min-w-0 flex-wrap items-center gap-2 text-xs' role='status'>
            <Badge variant='secondary'>{latest.items.length} {zh ? '项' : latest.items.length === 1 ? 'item' : 'items'}</Badge>
            <span>{zh ? '检查于' : 'Checked'} {time(latest.observedNs)}</span>
            {latest.requests > 1 && <span>{requestCount(zh, latest.requests)}</span>}
            {latest.processSequence && latest.sampledNs &&
              <span>{zh ? '进程样本' : 'Process sample'} #{latest.processSequence} · {time(latest.sampledNs)}</span>}
            {previous && <Badge variant='outline'>{changes} {zh ? '项区别' : changes === 1 ? 'difference' : 'differences'}</Badge>}
          </div>
          <p className='break-words text-xs text-muted-foreground'>
            {latest.source === 'linux_reserve' ? (zh ? 'Linux 技术储备' : 'Linux technical reserve') : 'Windows'}
            {latest.partial && (zh ? ' · 仅有部分结果，请查看各项来源和权限。' : ' · Partial results. Check each source and its access.')}
            {previous && (zh ? ' · 与上次检查对比。未再次观测到的项目可能已超出读取范围。'
              : ' · Compared with the last check. Items no longer observed may be outside the reading limits.')}
          </p>
          <div className='flex flex-wrap items-center gap-2'>
            {kinds.map((choice, i) => (
              <Button key={choice} size='sm' variant={kind === choice ? 'default' : 'outline'}
                aria-pressed={kind === choice} onClick={() => setKind(choice)}>{categories[i]}</Button>
            ))}
          </div>
          <div className='flex min-w-0 flex-wrap items-center gap-2'>
            <Input className='min-w-0 flex-1' autoComplete='off' aria-label={search} placeholder={search}
              value={filter} onChange={(e) => setFilter(e.target.value)} />
            {previous && <label className='flex items-center gap-2 text-sm'>
              <Checkbox checked={changed} onCheckedChange={(v) => setChanged(v === true)} />
              {zh ? '只看区别' : 'Differences only'}
            </label>}
          </div>
          {visible.length > 0 ? (
            <Table className='w-full table-fixed text-sm'>
              <TableHeader><TableRow>
                <TableHead>{zh ? '检查项与依据' : 'Item and evidence'}</TableHead>
                <TableHead className='w-28'>{zh ? '状态' : 'Status'}</TableHead>
              </TableRow></TableHeader>
              <TableBody>
                {visible.map(({ key, item, previous: old, change }) => (
                  <TableRow key={key}>
                    <TableCell className='whitespace-normal break-all align-top'>
                      <p className='font-medium'>{title(item)}</p>
                      <p className='text-xs text-muted-foreground'>{item.detail}</p>
                      {old && change === 'changed' && (
                        <p className='text-xs text-muted-foreground'>{zh ? '上次' : 'Previous'} · {state(old)} · {old.detail}</p>
                      )}
                    </TableCell>
                    <TableCell className='whitespace-normal break-words align-top'>
                      {change !== 'missing' && <p>{state(item)}</p>}
                      {change && <span className='text-xs text-muted-foreground'>
                        {change === 'changed' ? (zh ? '有变化' : 'Changed') : change === 'new'
                          ? (zh ? '新观测' : 'New') : (zh ? '未再观测到' : 'No longer seen')}
                      </span>}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          ) : (
            <p className='text-sm text-muted-foreground' role='status'>
              {kind === 'module' && !modules ? (zh ? '勾选加载文件后重新检查。' : 'Include loaded files and check again.')
                : kind === 'acl' && !selected.length ? (zh ? '选择文件或目录后重新检查。' : 'Choose files or folders and check again.')
                : zh ? '当前筛选下没有结果。' : 'No entries match these filters.'}
            </p>
          )}
        </>
      )}
    </>
  )
}
