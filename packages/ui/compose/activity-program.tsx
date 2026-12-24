import { formatBytes } from './api'

export type SharedSample = {
  sourcePid: number
  appsPid: number
  requests: number
  sequence: string
  sampledNs: string
  precisionNs: string | null
  partial: boolean
  programs: {
    name: string
    image: string
    logicalBytes: string
    allocatedBytes: string | null
    processes: { pid: number; name: string; startedNs: string }[]
  }[]
}

type ProgramSize = Pick<SharedSample['programs'][number], 'logicalBytes' | 'allocatedBytes'>

export function ProgramSizes({ program, zh }: { program: ProgramSize; zh: boolean }) {
  return (
    <span className='flex flex-wrap gap-2 text-xs text-muted-foreground'>
      <span>{zh ? '文件大小' : 'File size'} {formatBytes(Number(program.logicalBytes))}</span>
      <span>
        {zh ? '占用空间' : 'Size on disk'}{' '}
        {program.allocatedBytes === null
          ? (zh ? '未知' : 'Unknown')
          : formatBytes(Number(program.allocatedBytes))}
      </span>
    </span>
  )
}
