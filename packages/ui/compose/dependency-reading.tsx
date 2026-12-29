import { useCallback, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { RefreshCw } from 'lucide-react'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '../vendor/shadcn-admin/src/components/ui/card'
import { Checkbox } from '../vendor/shadcn-admin/src/components/ui/checkbox'
import { Input } from '../vendor/shadcn-admin/src/components/ui/input'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '../vendor/shadcn-admin/src/components/ui/table'
import { postCommand, runningPhase } from './api'
import { ProgramSizes } from './activity-program'
import { copyFor, requestCount, resolveLanguage } from './copy'
import { appendPage, dependencyTraceRequest, programChoices, type DependencyStartupCoverage, type ProgramList, type DependencyPage, type DependencyRow, type FileState } from './dependency-query'
import { cardSurface, useHost, usePrivateView, useRefreshState } from './shell'

type Providers = { sourcePid: number; dependencyPid: number }
type Cursor = Pick<DependencyPage, 'sample' | 'reader'>

const basename = (path: string) => path.split(/[\\/]/).at(-1) ?? path

export function DependencyReading({ sourcePid, dependencyPid }: Providers) {
  const state = useHost()
  const refresh = useRefreshState()
  const locale = resolveLanguage(state.language, state.systemLocale)
  const zh = locale === 'zh-CN'
  const copy = copyFor(state.language, state.systemLocale)
  const apps = state.plugins.find((p) => p.id === 'strata.apps')
  const selectedApps = apps?.enabled && state.onboarding.optedIn.includes(apps.id) && !apps.pending.length
  const appsPid = selectedApps && runningPhase(apps) === 'running' ? apps.pid ?? null : null
  const servicesPlugin = state.plugins.find((p) => p.id === 'strata.services')
  const selectedServices = !!servicesPlugin?.enabled && state.onboarding.optedIn.includes(servicesPlugin.id) && !servicesPlugin.pending.length
  const servicesPid = selectedServices && runningPhase(servicesPlugin) === 'running' ? servicesPlugin.pid ?? null : null
  const startupPlugin = state.plugins.find((p) => p.id === 'strata.startup')
  const selectedStartup = !!startupPlugin?.enabled && state.onboarding.optedIn.includes(startupPlugin.id) && !startupPlugin.pending.length
  const startupPid = selectedStartup && runningPhase(startupPlugin) === 'running' ? startupPlugin.pid ?? null : null
  const loadingDetails = useRef<{ appsPid: number; task: AbortController } | null>(null)
  const flightProviders = useRef<{ servicesPid: number | null; startupPid: number | null; task: AbortController } | null>(null)
  const resultProviders = useRef<{ servicesPid: number | null; startupPid: number | null } | null>(null)
  const [boundServices, setBoundServices] = useState<number | null>(null)
  const [boundStartup, setBoundStartup] = useState<number | null>(null)
  const [choices, setChoices] = useState<ProgramList | null>(null)
  const [selected, setSelected] = useState<string[]>([])
  const [input, setInput] = useState('')
  const [result, setResult] = useState<DependencyPage | null>(null)
  const [progress, setProgress] = useState('')
  const [error, setError] = useState<string | null>(null)
  const pending = useRef<AbortController | null>(null)
  const displayed = useRef<Cursor | null>(null)
  const busy = !!progress
  const request = useMemo(() => ({ command: 'shared-dependencies', sourcePid, dependencyPid }), [sourcePid, dependencyPid])

  const release = useCallback((cursor: Cursor | null) => {
    if (cursor) void postCommand({ ...request, op: 'clear', ...cursor })
  }, [request])
  const discard = useCallback(() => {
    loadingDetails.current = null
    flightProviders.current = null
    resultProviders.current = null
    pending.current?.abort()
    pending.current = null
    release(displayed.current)
    displayed.current = null
  }, [release])
  const reset = useCallback(() => {
    discard()
    setInput('')
    setBoundServices(null)
    setBoundStartup(null)
    setChoices(null)
    setSelected([])
    setResult(null)
    setProgress('')
    setError(null)
  }, [discard])

  usePrivateView(reset, discard)

  // 可选共享 Services/Startup 退出或暂停时，仅解除其绑定与对应结果，不破坏纯 Process+Dependency 查询。
  useLayoutEffect(() => {
    if (boundServices !== null && boundServices !== servicesPid) setBoundServices(null)
    if (boundStartup !== null && boundStartup !== startupPid) setBoundStartup(null)
    if (flightProviders.current) {
      const flight = flightProviders.current
      const lost =
        (flight.servicesPid !== null && flight.servicesPid !== servicesPid) ||
        (flight.startupPid !== null && flight.startupPid !== startupPid)
      if (lost) {
        flightProviders.current = null
        if (pending.current === flight.task) {
          flight.task.abort()
          pending.current = null
          setProgress('')
        }
      }
    }
    if (resultProviders.current) {
      const bound = resultProviders.current
      const lost =
        (bound.servicesPid !== null && bound.servicesPid !== servicesPid) ||
        (bound.startupPid !== null && bound.startupPid !== startupPid)
      if (lost) {
        resultProviders.current = null
        release(displayed.current)
        displayed.current = null
        setResult(null)
      }
    }
  }, [boundServices, boundStartup, servicesPid, startupPid, release])

  // Apps 失效只清除额外字段和相关请求。依赖图、翻页操作和手动选择仍归原来的两个实例。
  useLayoutEffect(() => {
    if (loadingDetails.current && loadingDetails.current.appsPid !== appsPid) {
      const flight = loadingDetails.current
      loadingDetails.current = null
      if (pending.current === flight.task) {
        flight.task.abort()
        pending.current = null
        setProgress('')
      }
    }
    setChoices((previous) => {
      if (!previous?.details || previous.details.appsPid === appsPid) return previous
      const copy = { ...previous }
      delete copy.details
      return copy
    })
  }, [appsPid])

  function select(path: string) {
    if (pending.current || !path) return
    const chosen = selected.includes(path)
    if (!chosen && selected.length >= 8) return
    discard()
    setError(null)
    setResult(null)
    setSelected(chosen ? selected.filter((item) => item !== path) : [...selected, path])
  }

  async function inspect(list: boolean, withApps = false) {
    if (withApps && appsPid === null) return
    if (document.hidden || pending.current || (!list && !selected.length)) return
    const task = new AbortController()
    pending.current = task
    const current = () => !task.signal.aborted && !document.hidden && pending.current === task
    setError(null)
    setProgress(zh ? '等待进程采样…' : 'Waiting for a process sample…')
    if (!list) setResult(null)
    let graph: DependencyPage | null = null
    let received: Cursor | null = null
    try {
      if (list) {
        setChoices(null)
        const chosenApps = withApps ? appsPid : null
        if (chosenApps !== null) loadingDetails.current = { appsPid: chosenApps, task }
        const reply = await postCommand<unknown>(chosenApps === null
          ? { ...request, op: 'programs' }
          : { ...request, op: 'activity', appsPid: chosenApps }, task.signal)
        if (!current()) return
        await refresh()
        if (!current()) return
        const data = reply.ok ? programChoices(reply.data, sourcePid, dependencyPid, chosenApps) : null
        if (!data) throw new Error(reply.error ?? 'invalid_record')
        setChoices(data)
        return
      }
      // 即使用户在首个响应前离开，也要用返回的精确游标释放迟到的结果。
      const traceServices = boundServices
      const traceStartup = boundStartup
      const traceCmd = dependencyTraceRequest(sourcePid, dependencyPid, selected, traceServices, traceStartup)
      if (!traceCmd) throw new Error('invalid_input')
      flightProviders.current = { servicesPid: traceServices, startupPid: traceStartup, task }
      const expectedShared = { sharedServices: traceServices !== null, sharedStartup: traceStartup !== null }
      const first = await postCommand<DependencyPage>(traceCmd)
      if (first.data?.sample) received = { sample: first.data.sample, reader: first.data.reader }
      if (!current()) return
      if (!first.ok) throw new Error(first.error ?? 'unavailable')
      graph = appendPage(null, first.data, expectedShared)
      while (graph && graph.next !== null) {
        setProgress(zh ? `已核对 ${graph.next} / ${graph.total} 行` : `Checked ${graph.next} of ${graph.total} rows`)
        const reply: Awaited<ReturnType<typeof postCommand<DependencyPage>>> = await postCommand<DependencyPage>({
          ...request, op: 'page', paths: selected, sample: graph.sample, reader: graph.reader, offset: graph.next,
        }, task.signal)
        if (!current()) return
        if (!reply.ok) throw new Error(reply.error ?? 'unavailable')
        graph = appendPage(graph, reply.data, expectedShared)
      }
      if (!graph) throw new Error('invalid_record')
      await refresh()
      if (!current()) return
      displayed.current = { sample: graph.sample, reader: graph.reader }
      resultProviders.current = { servicesPid: traceServices, startupPid: traceStartup }
      received = null
      setResult(graph)
    } catch (reason) {
      if (current()) {
        if (!list) {
          release(displayed.current)
          displayed.current = null
          resultProviders.current = null
          setResult(null)
        }
        setError(reason instanceof Error ? reason.message : 'unavailable')
        await refresh()
      }
    } finally {
      release(received)
      if (loadingDetails.current?.task === task) loadingDetails.current = null
      if (flightProviders.current?.task === task) flightProviders.current = null
      if (pending.current === task) {
        pending.current = null
        setProgress('')
      }
    }
  }

  const details = choices?.details?.appsPid === appsPid ? choices?.details : undefined
  const typed = input.trim()
  const available = [...selected, ...(choices?.paths ?? []).filter((path) => !selected.includes(path))]
  const manual = zh ? '本机程序完整路径' : 'Full local program path'
  return (
    <>
      <div className='flex flex-wrap items-center gap-2'>
        <Button size='sm' variant={selected.length ? 'outline' : 'default'} disabled={busy} onClick={() => void inspect(true)}>
          <RefreshCw className='size-3.5' />
          {zh ? '列出运行程序' : 'List running programs'}
        </Button>
        {appsPid !== null ? (
          <Button size='sm' variant='outline' disabled={busy} onClick={() => void inspect(true, true)}>
            {zh ? '查看占用和进程号' : 'Show sizes and PIDs'}
          </Button>
        ) : (
          <Link className='text-xs underline text-primary' to='/plugins'>
            {selectedApps
              ? (zh ? '在插件中心重新启用 StrataApps，查看占用和进程号' : 'Restart StrataApps in Plugins for sizes and PIDs')
              : (zh ? '启用 StrataApps 查看占用和进程号' : 'Enable StrataApps for sizes and PIDs')}
          </Link>
        )}
        <Link className='text-xs underline text-primary' to='/settings'>{copy.pluginsScope}</Link>
        <Link className='text-xs underline text-primary' to='/history/apps'>{copy.appArchiveSharedLink}</Link>
      </div>
      <p className='text-xs text-muted-foreground'>
        {zh
          ? '仅列出所选范围内的程序，最多核对 128 个进程。程序已关闭时，也可添加文件路径。检查不会运行程序。'
          : 'The list covers up to 128 processes in scope. You can also add a stopped program by path. Checking a file never launches it.'}
      </p>
      <form className='flex min-w-0 flex-wrap items-center gap-2' onSubmit={(event) => {
        event.preventDefault()
        if (typed && !selected.includes(typed) && selected.length < 8 && !busy) {
          select(typed)
          setInput('')
        }
      }}>
        <Input className='min-w-0 flex-1' aria-label={manual} placeholder={manual} autoComplete='off'
          value={input} disabled={busy} onChange={(event) => setInput(event.target.value)} />
        <Button size='sm' type='submit' variant='outline' disabled={busy || !typed || selected.includes(typed) || selected.length >= 8}>
          {zh ? '添加路径' : 'Add path'}
        </Button>
      </form>
      {choices ? (
        <p role='status' className='break-words text-xs text-muted-foreground'>
          {zh ? '程序列表' : 'Program list'} #{choices.sequence} · {choices.paths.length} {zh ? '个程序' : 'programs'}
          {choices.requests && choices.requests > 1 ? ` · ${requestCount(zh, choices.requests)}` : null}
          {details ? ` · ${new Date(Number(BigInt(choices.sampledNs) / 1000000n)).toLocaleString(locale)}` : null}
          {details?.partial ? (zh ? ' · 部分文件详情无法核对' : ' · Some file details could not be verified') : null}
          {choices.partial ? (zh ? ' · 仅列出可核对的部分' : ' · Partial list') : null}
          {!choices.paths.length ? (zh ? ' · 请核对范围或启动所选目录中的程序。' : ' · Check the scope or start a program in the chosen folder.') : null}
        </p>
      ) : null}
      {available.length > 0 ? (
        <div className='max-h-64 min-w-0 divide-y overflow-auto rounded-md border'>
          {available.map((path) => {
            const index = selected.indexOf(path)
            const detail = details?.byPath.get(path)
            return (
              <label key={path} className='flex min-w-0 cursor-pointer items-center gap-3 p-3 text-sm'>
                <Checkbox checked={index >= 0} disabled={busy || (index < 0 && selected.length >= 8)}
                  aria-label={path} onCheckedChange={() => select(path)} />
                <span className='min-w-0 break-all'>
                  <span className='font-medium'>{index >= 0 ? `${index + 1} · ` : ''}{basename(path)}</span>
                  <span className='block text-xs text-muted-foreground'>{path}</span>
                  {detail ? (
                    <span className='mt-1 flex min-w-0 flex-wrap gap-x-3 gap-y-1 text-xs'>
                      <ProgramSizes program={detail} zh={zh} />
                      <span className='min-w-0 text-muted-foreground'>PID {detail.pids.join(', ')}</span>
                    </span>
                  ) : details && choices?.paths.includes(path) ? (
                    <span className='block text-xs text-muted-foreground'>
                      {zh ? '未能核对这个路径的文件详情' : 'File details unavailable for this path'}
                    </span>
                  ) : null}
                </span>
              </label>
            )
          })}
        </div>
      ) : null}
      <div className='flex min-w-0 flex-col gap-1.5'>
        <div className='flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1.5'>
          <label className='flex min-w-0 items-center gap-2 text-xs'>
            <Checkbox
              checked={boundServices !== null}
              disabled={busy || servicesPid === null}
              onCheckedChange={(checked) => {
                if (busy) return
                discard()
                setError(null)
                setResult(null)
                setBoundServices(checked === true ? servicesPid : null)
              }}
            />
            <span>{zh ? '复用 StrataServices 服务配置（避免重复扫描服务控制管理器）' : 'Reuse StrataServices configuration (skip duplicate service scan)'}</span>
          </label>
          {servicesPid === null ? (
            <Link className='text-xs underline text-primary' to='/plugins'>
              {selectedServices
                ? (zh ? '在插件中心恢复或重启 StrataServices' : 'Resume or restart StrataServices in Plugins')
                : (zh ? '在插件中心开启 StrataServices' : 'Turn on StrataServices in Plugins')}
            </Link>
          ) : null}
        </div>
        <div className='flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1.5'>
          <label className='flex min-w-0 items-center gap-2 text-xs'>
            <Checkbox
              checked={boundStartup !== null}
              disabled={busy || startupPid === null}
              onCheckedChange={(checked) => {
                if (busy) return
                discard()
                setError(null)
                setResult(null)
                setBoundStartup(checked === true ? startupPid : null)
              }}
            />
            <span>{zh ? '关联 StrataStartup 启动项与计划任务' : 'Link StrataStartup items and scheduled tasks'}</span>
          </label>
          {startupPid === null ? (
            <Link className='text-xs underline text-primary' to='/plugins'>
              {selectedStartup
                ? (zh ? '在插件中心恢复或重启 StrataStartup' : 'Resume or restart StrataStartup in Plugins')
                : (zh ? '在插件中心开启 StrataStartup' : 'Turn on StrataStartup in Plugins')}
            </Link>
          ) : null}
        </div>
      </div>
      <div className='flex flex-wrap items-center gap-2'>
        <Button size='sm' disabled={busy || !selected.length} onClick={() => void inspect(false)}>
          {result ? (zh ? '重新检查并对比' : 'Check again and compare') : (zh ? '检查依赖' : 'Check dependencies')}
        </Button>
        <Badge variant='secondary'>{zh ? '已选' : 'Selected'} {selected.length}/8</Badge>
        {busy || available.length || input || error || choices || boundServices !== null || boundStartup !== null ? (
          <Button size='sm' variant='outline' onClick={reset}>
            {busy ? (zh ? '取消并清除' : 'Cancel and clear') : (zh ? '清除选择和结果' : 'Clear selection and results')}
          </Button>
        ) : null}
        {busy ? <span role='status' className='text-xs'>{progress}</span> : null}
      </div>
      {error ? (
        <p role='alert' className='break-words text-sm text-destructive'>
          {error === 'busy' ? (zh ? '同时查看的请求较多，请稍后再试。' : 'Several requests are in progress. Try again shortly.')
            : error === 'paused'
            ? (zh ? '所选采集器已暂停。请在插件中心恢复，或取消勾选对应共享源。' : 'A selected collector is paused. Resume it in Plugins or uncheck that shared source.')
            : error === 'resource_limit' || error === 'invalid_input'
            ? (zh ? '请选择不重复的本机程序。路径过长或结果过大时，请减少选择。' : 'Choose distinct local programs. Select fewer if the paths or results are too large.')
            : error === 'missing' || error === 'changed_during_inspection'
              ? (zh ? '文件或本次采样已变化，请核对路径并重新检查。' : 'The file or sample changed. Check the paths and try again.')
              : (zh ? '未能读取依赖。请核对文件是否存在、监测范围和插件状态，再重试。' : 'Check that the files exist, are in scope and the required plugins are running. Then try again.')}
        </p>
      ) : null}
      {result ? <DependencyResults key={result.sample} result={result} paths={selected} /> : null}
    </>
  )
}

function DependencyResults({ result, paths }: { result: DependencyPage; paths: string[] }) {
  const state = useHost()
  const locale = resolveLanguage(state.language, state.systemLocale)
  const zh = locale === 'zh-CN'
  const surface = cardSurface(state.theme, state.uiStyle ?? undefined)
  const [search, setSearch] = useState('')
  const [sharedOnly, setSharedOnly] = useState(false)
  const time = (ns: string) => new Date(Number(BigInt(ns) / 1000000n)).toLocaleString(locale)
  const programs = result.rows.filter((r) => r.kind === 'image')
  const processes = result.rows.filter((r) => r.kind === 'process')
  const libraries = result.rows.filter((r) => r.kind === 'module')
  const prior = result.rows.filter((r) => r.kind === 'prior_mapping')
  const services = result.rows.filter((r) => r.kind === 'service' || r.kind === 'driver')
  const startupRows = result.rows.filter((r) => r.kind === 'startup' || r.kind === 'task')
  const program = (index: number) => `${index + 1} · ${basename(paths[index] ?? '—')}`
  const byProcess = new Map(processes.map((r) => [r.id, r]))
  const pids = (ids: number[]) => ids.map((id) => byProcess.get(id)?.pid ?? '—').join(', ')
  const file = (s: FileState) => {
    if (s === 'present') return zh ? '同目录文件仍在' : 'File present beside program'
    if (s === 'missing') return zh ? '同目录文件已缺失' : 'File missing beside program'
    if (s === 'unknown') return zh ? '文件状态未知' : 'File state unknown'
    return null
  }
  const coverage = {
    complete: zh ? '已核对配置' : 'Configuration checked',
    partial: zh ? '部分配置' : 'Partial configuration',
    active_only: zh ? '仅活动服务' : 'Active services only',
    unavailable: zh ? '暂不可用' : 'Unavailable',
  }
  const startupCoverage: Record<DependencyStartupCoverage, string> = {
    windows: zh ? 'Windows 启动配置' : 'Windows startup',
    host_files: zh ? '宿主启动文件' : 'Host files',
    partial: zh ? '部分覆盖' : 'Partial coverage',
    unavailable: zh ? '暂不可用' : 'Unavailable',
  }
  const match = search.trim().toLocaleLowerCase(locale)
  const matches = (r: DependencyRow) => 'name' in r && r.name.toLocaleLowerCase(locale).includes(match)
  const filtered = libraries.filter((r) => (!sharedOnly || r.shared) && matches(r))
  const cell = 'whitespace-normal break-all align-top'
  const hint = zh ? '按库文件名筛选' : 'Filter by library name'
  return (
    <>
      <div role='status' className='flex flex-wrap items-center gap-2 text-xs'>
        <Badge variant='secondary'>{zh ? '进程样本' : 'Process sample'} #{result.processSequence}</Badge>
        {result.servicesSequence ? (
          <Badge variant='outline'>{zh ? '服务样本' : 'Services sample'} #{result.servicesSequence}</Badge>
        ) : null}
        {result.startupSequence ? (
          <Badge variant='outline'>{zh ? '启动项样本' : 'Startup sample'} #{result.startupSequence}</Badge>
        ) : null}
        {result.requests ? <span>{requestCount(zh, result.requests)}</span> : null}
        <span>{zh ? '采样完成于' : 'Sample completed'} {time(result.sampledNs)} · {result.source}</span>
        <span>{zh ? '服务' : 'Services'} · {coverage[result.services]}</span>
        {result.startup && (result.startupSequence || result.startup !== 'unavailable')
          ? <span>{zh ? '启动项' : 'Startup'} · {startupCoverage[result.startup]}</span> : null}
      </div>
      <p className='text-xs text-muted-foreground'>
        {zh ? '检查可使用正在采集的进程样本。如果刚启动或关闭了程序，请再检查一次。'
          : 'A scan may already be in progress when you check. If you just started or closed a program, check again.'}
      </p>
      {result.partial ? (
        <p className='text-sm text-muted-foreground' role='alert'>
          {zh ? '仅显示部分结果。采样可能达到上限，或有进程无法完整读取。可减少选择并重试。' : 'Partial results. A limit was reached or a process could not be read in full. Try fewer programs.'}
        </p>
      ) : null}
      <div className='grid min-w-0 gap-3 md:grid-cols-2'>
        {paths.map((path, app) => {
          const image = programs.find((r) => r.app === app)
          return (
            <Card className={`${surface.className} min-w-0 gap-2 py-3`} data-kind={surface.kind} key={path}>
              <CardHeader className='min-w-0 px-3'>
                <CardTitle role='heading' aria-level={2} className='break-all text-sm'>{program(app)}</CardTitle>
                <CardDescription className='break-all text-xs'>{path}</CardDescription>
              </CardHeader>
              <CardContent className='flex min-w-0 flex-col gap-1 px-3 text-xs'>
                {image?.nameCollision ? <span>{zh ? '有同名程序，请核对目录。' : 'Same name in another folder. Check the path.'}</span> : null}
                {image?.observed === 0 ? <span>{zh ? '本次未观察到运行实例' : 'No running instance observed in this sample'}</span> : null}
                {processes.filter((r) => r.app === app).map((r) => (
                  <div key={r.id} className='flex flex-wrap gap-2'>
                    <span className='ws-mono'>PID {r.pid}</span>
                    <span>{zh ? '启动' : 'Started'} {r.startedNs ? time(r.startedNs) : (zh ? '未知' : 'Unknown')}</span>
                    {r.partial ? <span>{zh ? '部分可见' : 'Partial'}</span> : null}
                  </div>
                ))}
              </CardContent>
            </Card>
          )
        })}
      </div>
      {prior.length ? (
        <>
          <h2 className='text-sm font-semibold'>{zh ? '与上次检查对比' : 'Changes since the last check'}</h2>
          <p className='text-xs text-muted-foreground'>
            {zh ? '先前加载的同目录文件现在未被该程序使用。其他程序仍可能需要它们，不能据此判断可以删除。'
              : 'These files were previously loaded from the program folder. Other programs may still need them. This check cannot determine whether removal is safe.'}
          </p>
          {prior.map((r, i) => (
            <div className='flex flex-wrap items-center gap-2 break-all text-sm' key={i}>
              <span>{program(r.app)}</span><span className='font-medium'>{r.name}</span>
              <Badge variant='outline'>{file(r.localFile)}</Badge>
              {r.stillObserved ? <span>{zh ? '其他所选程序仍在使用' : 'Still used by another selected program'}</span>
                : r.remnantCandidate ? <span>{zh ? '疑似残留，需进一步核实' : 'Possible remnant. Verify separately.'}</span> : null}
            </div>
          ))}
        </>
      ) : null}
      <div className='flex flex-wrap items-center justify-between gap-2'>
        <h2 className='text-sm font-semibold'>{zh ? '已加载的库' : 'Loaded libraries'} · {filtered.length}/{libraries.length}</h2>
        <Badge variant='secondary'>{zh ? '多程序共享' : 'Shared by programs'} · {libraries.filter((r) => r.shared).length}</Badge>
      </div>
      <div className='flex min-w-0 flex-wrap items-center gap-3'>
        <Input className='min-w-0 flex-1' value={search} placeholder={hint} aria-label={hint} onChange={(e) => setSearch(e.target.value)} />
        <label className='flex items-center gap-2 text-sm'>
          <Checkbox checked={sharedOnly} onCheckedChange={(checked) => setSharedOnly(checked === true)} />
          {zh ? '仅看共享' : 'Shared only'}
        </label>
      </div>
      <p className='text-xs text-muted-foreground'>
        {zh ? '共享表示不同程序加载了同一路径的库。同名文件可能不同。运行时提示不能证明版本、兼容性或安装归属。'
          : 'Shared means different programs loaded the same library path. Names can repeat. Runtime hints do not prove version, compatibility or ownership.'}
      </p>
      {filtered.length ? (
        <Table className='w-full table-fixed' aria-label={zh ? '已加载的库' : 'Loaded libraries'}>
          <TableHeader>
            <TableRow>
              <TableHead className={cell}>{zh ? '库文件' : 'Library'}</TableHead>
              <TableHead className={cell}>{zh ? '使用程序' : 'Loaded by'}</TableHead>
              <TableHead className={cell}>{zh ? '观察结果' : 'Evidence'}</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {filtered.map((r) => (
              <TableRow key={r.id}>
                <TableCell className={cell}>
                  <span className='font-medium'>{r.name}</span>
                  {r.runtimeHint ? <div className='text-xs text-muted-foreground'>{zh ? '运行时提示' : 'Runtime hint'} · {r.runtimeHint}</div> : null}
                </TableCell>
                <TableCell className={cell}>
                  {r.users.map((i) => <div key={i}>{program(i)}</div>)}
                  <div className='text-xs text-muted-foreground'>PID {pids(r.processes)}</div>
                </TableCell>
                <TableCell className={cell}>
                  <div className='flex flex-wrap gap-1'>
                    <Badge variant={r.shared ? 'secondary' : 'outline'}>{r.shared ? (zh ? '已共享' : 'Shared') : (zh ? '单个程序' : 'One program')}</Badge>
                    {r.nameCollision ? <Badge variant='outline'>{zh ? '同名异址' : 'Same name'}</Badge> : null}
                  </div>
                  {r.localFile ? <div className='mt-1 text-xs text-muted-foreground'>{file(r.localFile)}</div> : null}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      ) : <p className='text-sm'>{libraries.length ? (zh ? '没有匹配的库，请更改筛选条件。' : 'No matches. Change the filters.')
        : (zh ? '本次未观察到已加载的库。请在程序运行时再检查。' : 'No loaded libraries observed. Check again while a program is running.')}</p>}
      <h2 className='text-sm font-semibold'>{zh ? '关联服务与驱动' : 'Related services and drivers'} · {services.length}</h2>
      {!services.length ? <p className='text-xs text-muted-foreground'>{zh ? '本次可见范围内没有关联记录。' : 'No links were visible in this sample.'}</p> : null}
      {services.map((r, i) => (
        <div key={i} className='flex flex-wrap items-center gap-2 break-all text-sm'>
          <Badge variant='outline'>{r.kind === 'driver' ? (zh ? '驱动' : 'Driver') : (zh ? '服务' : 'Service')}</Badge>
          <span className='font-medium'>{r.name}</span>
          {r.via === 'pid'
            ? <span>{zh ? '同次采样' : 'Same sample'} · PID {pids([r.process])}</span>
            : <span>{zh ? '配置路径' : 'Configured path'} · {program(r.app)} · {r.state} · {time(r.sampledNs)}</span>}
        </div>
      ))}
      {result.startupSequence || startupRows.length > 0 ? (
        <>
          <h2 className='text-sm font-semibold'>{zh ? '关联启动项与计划任务' : 'Related startup items and scheduled tasks'} · {startupRows.length}</h2>
          {!startupRows.length ? (
            <p className='text-xs text-muted-foreground'>
              {zh ? '本次可见范围内没有关联启动项或计划任务。' : 'No related startup items or scheduled tasks were visible in this sample.'}
            </p>
          ) : null}
          {startupRows.map((r, i) => {
            const stateLabel = r.state
              ?? (typeof r.enabled === 'boolean' ? (r.enabled ? (zh ? '已开启' : 'Active') : (zh ? '已停用' : 'Disabled')) : null)
            return (
              <div key={i} className='flex flex-wrap items-center gap-2 break-all text-sm'>
                <Badge variant='outline'>{r.kind === 'task' ? (zh ? '计划任务' : 'Task') : (zh ? '启动项' : 'Startup')}</Badge>
                <span className='font-medium'>{r.name}</span>
                <span>
                  {program(r.app)}
                  {r.origin ? ` · ${r.origin}` : ''}
                  {r.scope ? ` · ${r.scope}` : ''}
                  {stateLabel ? ` · ${stateLabel}` : ''}
                  {r.sampledNs ? ` · ${time(r.sampledNs)}` : ''}
                </span>
              </div>
            )
          })}
        </>
      ) : null}
    </>
  )
}
