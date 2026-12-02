import { useEffect, useRef } from 'react'
import coreHtml from '../vendor/ui-moments/gallery/originals/index.html'
import { originalLoaders } from '../vendor/ui-moments/gallery/loaders/originals.mjs'
import { mountInk } from './ink-switch.js'

type OriginalLoaderEntry = {
  key: string
  name: string
  nameZh: string
  group: string
  className: string
  parts: string[]
  defaults: { size: number; color: string; speed: number }
  darkColor: string
}

export const ALL_MOMENTS_LOADERS = originalLoaders as OriginalLoaderEntry[]

function between(source: string, start: string, end: string) {
  const from = source.indexOf(start)
  const to = source.indexOf(end, from + start.length)
  if (from < 0 || to < 0) throw new Error(start)
  return source.slice(from + start.length, to)
}

function inkButton() {
  const section = between(coreHtml, '<!-- standalone:ink-switch -->', '<!-- /standalone:ink-switch -->')
  const start = section.indexOf('<button class="ink"')
  const end = section.indexOf('</button>', start)
  return section.slice(start, end + '</button>'.length)
}

export function InkSwitch({
  checked,
  label,
  dark,
  onChange,
}: {
  checked: boolean
  label: string
  dark: boolean
  onChange: (checked: boolean) => void
}) {
  const host = useRef<HTMLDivElement>(null)
  const onChangeRef = useRef(onChange)
  onChangeRef.current = onChange

  useEffect(() => {
    const node = host.current
    if (!node) return
    const shadow = node.shadowRoot ?? node.attachShadow({ mode: 'open' })
    if (shadow.childNodes.length > 0) return
    // External stylesheet satisfies CSP style-src 'self' without 'unsafe-inline'.
    shadow.innerHTML = `<link rel="stylesheet" href="./moments.css">${inkButton()}`
    const ink = shadow.querySelector<HTMLButtonElement>('.ink')
    ink?.addEventListener('change', () => {
      onChangeRef.current(ink.getAttribute('aria-checked') === 'true')
    })
    mountInk(shadow)
  }, [])

  useEffect(() => {
    const node = host.current
    const ink = node?.shadowRoot?.querySelector('.ink')
    if (!node || !ink) return
    node.dataset.theme = dark ? 'dark' : 'light'
    ink.setAttribute('aria-checked', String(checked))
    ink.setAttribute('aria-label', label)
  }, [checked, dark, label])

  return <div ref={host} />
}

export function MomentsLoader({
  loaderKey,
  dark,
  size = 44,
  label,
}: {
  loaderKey: string
  dark: boolean
  size?: number
  label: string
}) {
  const host = useRef<HTMLDivElement>(null)
  const item =
    ALL_MOMENTS_LOADERS.find((entry) => entry.key === loaderKey) ??
    ALL_MOMENTS_LOADERS.find((entry) => entry.key === 'signal-return') ??
    ALL_MOMENTS_LOADERS[0]

  useEffect(() => {
    const node = host.current
    if (!node || !item) return
    const shadow = node.shadowRoot ?? node.attachShadow({ mode: 'open' })
    shadow.textContent = ''
    // Reuse upstream structure and external stylesheet without an inline style element or attribute.
    const link = document.createElement('link')
    link.rel = 'stylesheet'
    link.href = './moments.css'
    const rootSpan = document.createElement('span')
    rootSpan.className = item.className
    rootSpan.style.setProperty('--size', `${size}px`)
    rootSpan.style.setProperty('--color', dark ? item.darkColor : item.defaults.color)
    rootSpan.style.setProperty('--period', `${item.defaults.speed}s`)
    for (const part of item.parts) {
      const partSpan = document.createElement('span')
      partSpan.className = part
      rootSpan.append(partSpan)
    }
    shadow.append(link, rootSpan)
  }, [dark, item, size])

  if (!item) return null
  return <div ref={host} role='status' aria-label={label} />
}

export function SignalReturn({ dark, label }: { dark: boolean; label: string }) {
  return <MomentsLoader loaderKey='signal-return' dark={dark} size={108} label={label} />
}

export function HoldConfirmButton({
  label,
  doneLabel,
  dark,
  disabled,
  onConfirm,
}: {
  label: string
  doneLabel: string
  dark: boolean
  disabled?: boolean
  onConfirm: () => void
}) {
  const host = useRef<HTMLDivElement>(null)
  const onConfirmRef = useRef(onConfirm)
  onConfirmRef.current = onConfirm

  useEffect(() => {
    const node = host.current
    if (!node) return
    const shadow = node.shadowRoot ?? node.attachShadow({ mode: 'open' })
    if (shadow.childNodes.length === 0) {
      const link = document.createElement('link')
      link.rel = 'stylesheet'
      link.href = './moments.css'
      const btn = document.createElement('button')
      btn.type = 'button'
      btn.className = 'hold'
      const fill = document.createElement('span')
      fill.className = 'hold-fill'
      const textSpan = document.createElement('span')
      textSpan.className = 'hold-label'
      textSpan.textContent = label
      const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg')
      svg.setAttribute('class', 'hold-check')
      svg.setAttribute('viewBox', '0 0 24 24')
      const path = document.createElementNS('http://www.w3.org/2000/svg', 'path')
      path.setAttribute('d', 'M5 12.5l4.5 4.5L19 7')
      svg.append(path)
      btn.append(fill, textSpan, svg)
      shadow.append(link, btn)

      let timer = 0
      let anim: Animation | null = null
      const clearHold = () => {
        if (timer) {
          window.clearTimeout(timer)
          timer = 0
        }
        anim?.cancel()
        anim = null
        delete btn.dataset.holding
      }
      const startHold = () => {
        if (btn.disabled || btn.dataset.done !== undefined) return
        clearHold()
        btn.dataset.holding = ''
        anim = fill.animate([{ scale: '0 1' }, { scale: '1 1' }], {
          duration: 900,
          easing: 'linear',
          fill: 'forwards',
        })
        timer = window.setTimeout(() => {
          delete btn.dataset.holding
          btn.dataset.done = ''
          textSpan.textContent = doneLabel
          onConfirmRef.current()
          window.setTimeout(() => {
            delete btn.dataset.done
            textSpan.textContent = label
            anim?.cancel()
          }, 1200)
        }, 900)
      }
      btn.addEventListener('pointerdown', startHold)
      btn.addEventListener('pointerup', clearHold)
      btn.addEventListener('pointerleave', clearHold)
      btn.addEventListener('pointercancel', clearHold)
    }
    const btn = shadow.querySelector<HTMLButtonElement>('.hold')
    const textSpan = shadow.querySelector<HTMLElement>('.hold-label')
    node.dataset.theme = dark ? 'dark' : 'light'
    if (btn) btn.disabled = Boolean(disabled)
    if (textSpan && btn?.dataset.done === undefined) textSpan.textContent = label
  }, [dark, disabled, doneLabel, label])

  return <div ref={host} />
}
