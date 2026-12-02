import { useEffect, useRef } from 'react'
import coreHtml from '../vendor/ui-moments/gallery/originals/index.html'
import { originalLoaders } from '../vendor/ui-moments/gallery/loaders/originals.mjs'
import { mountInk } from './ink-switch.js'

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

export function SignalReturn({ dark, label }: { dark: boolean; label: string }) {
  const host = useRef<HTMLDivElement>(null)
  const item = originalLoaders.find((entry: { key: string }) => entry.key === 'signal-return')

  useEffect(() => {
    const node = host.current
    if (!node || !item) return
    const shadow = node.shadowRoot ?? node.attachShadow({ mode: 'open' })
    if (shadow.childNodes.length === 0) {
      // Reuse upstream structure and external stylesheet without an inline style element or attribute.
      const link = document.createElement('link')
      link.rel = 'stylesheet'
      link.href = './moments.css'
      const rootSpan = document.createElement('span')
      rootSpan.className = item.className
      for (const part of item.parts) {
        const partSpan = document.createElement('span')
        partSpan.className = part
        rootSpan.append(partSpan)
      }
      shadow.append(link, rootSpan)
    }
    const rootSpan = shadow.querySelector<HTMLElement>(`.${item.className}`)
    if (!rootSpan) return
    rootSpan.style.setProperty('--size', `${item.defaults.size}px`)
    rootSpan.style.setProperty('--color', dark ? item.darkColor : item.defaults.color)
    rootSpan.style.setProperty('--period', `${item.defaults.speed}s`)
  }, [dark, item])

  if (!item) return null
  return <div ref={host} role='status' aria-label={label} />
}
