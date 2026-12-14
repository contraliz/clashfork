import { memo, useId, useRef, useState, type KeyboardEvent } from 'react'
import type { NodeView } from '../types'
import { Button, IconButton, Panel, Toolbar } from './ui'

interface Props {
  nodes: NodeView[]
  label: string
  value: string
  onChange: (value: string) => void
  routes?: boolean
  placeholder?: string
  disabled?: boolean
  autoFocus?: boolean
}

// Keep the native picker and keyboard shortcuts. Search is opt-in, and its
// result list only exists for the picker that is currently open.
const Options = memo(function Options({ nodes, prefix }: { nodes: NodeView[]; prefix: string }) {
  const groups = new Map<string, NodeView[]>()
  for (const node of nodes) {
    if (node.missing) continue
    const group = groups.get(node.serviceId)
    if (group) group.push(node)
    else groups.set(node.serviceId, [node])
  }
  return [...groups].map(([id, group]) => (
    <optgroup key={id} label={group[0].serviceTitle}>
      {group.map(node => (
        <option key={node.id} value={prefix + node.id}>{node.displayName} · {node.protocol}</option>
      ))}
    </optgroup>
  ))
})

export function NodeSelect({ nodes, label, value, onChange, routes, placeholder = 'Select a node', disabled, autoFocus }: Props) {
  const id = useId()
  const trigger = useRef<HTMLDivElement>(null)
  const popup = useRef<HTMLDivElement>(null)
  const [query, setQuery] = useState<string | null>(null)
  const prefix = routes ? 'node:' : ''
  const selected = nodes.find(node => prefix + node.id === value)
  const unavailable = routes && value.startsWith(prefix) && !selected
  const terms = query?.trim().toLowerCase().split(/\s+/)
  const matches = terms ? nodes.filter(node => {
    if (node.missing) return false
    const text = [node.serviceTitle, node.displayName, node.protocol].join(' ').toLowerCase()
    return terms.every(term => text.includes(term))
  }) : []

  function close() {
    popup.current?.hidePopover()
    trigger.current?.querySelector('button')?.focus()
  }

  function choose(node: NodeView) {
    close()
    if (!disabled && prefix + node.id !== value) onChange(prefix + node.id)
  }

  function navigate(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      event.preventDefault()
      close()
    }
    if (event.key === 'Enter' && event.target instanceof HTMLInputElement && matches.length === 1) {
      event.preventDefault()
      choose(matches[0])
    }
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return
    event.preventDefault()
    const items = Array.from(event.currentTarget.querySelectorAll<HTMLElement>('input,button'))
    const index = items.indexOf(document.activeElement as HTMLElement)
    items[(index + (event.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length]?.focus()
  }

  return <div className="node-select" ref={trigger}>
    <select aria-label={label} value={value} disabled={disabled} data-autofocus={autoFocus || undefined}
      onChange={event => onChange(event.target.value)}>
      {routes ? <><option value="direct">Direct</option><option value="block">Block</option></>
        : <option value="">{placeholder}</option>}
      {selected?.missing && <option value={value} disabled>{selected.displayName} · Missing</option>}
      {unavailable && <option value={value} disabled>Unavailable proxy · missing</option>}
      <Options nodes={nodes} prefix={prefix} />
    </select>
    <IconButton icon="search" label="Search nodes" popoverTarget={id} aria-haspopup="dialog"
      disabled={disabled || !nodes.some(node => !node.missing)} />
    <div id={id} ref={popup} popover="auto" role="dialog" aria-label="Search nodes" className="node-search"
      onKeyDown={navigate}
      onToggle={event => {
        if (event.newState === 'closed') return setQuery(null)
        const rect = trigger.current!.getBoundingClientRect()
        const panel = event.currentTarget
        const above = rect.bottom > innerHeight / 2
        panel.style.left = Math.max(8, Math.min(rect.right - panel.offsetWidth, innerWidth - panel.offsetWidth - 8)) + 'px'
        panel.style.top = above ? 'auto' : rect.bottom + 4 + 'px'
        panel.style.bottom = above ? innerHeight - rect.top + 4 + 'px' : 'auto'
        setQuery('')
        panel.querySelector('input')?.focus()
      }}>
      <Panel>
        <Toolbar>
          <input aria-label="Filter nodes" placeholder="Service, node or protocol" type="search"
            value={query ?? ''} onChange={event => setQuery(event.target.value)} />
        </Toolbar>
        <div className="node-search-results">
          {matches.map(node => <Button key={node.id} variant="quiet" aria-pressed={value === prefix + node.id}
            disabled={disabled} onClick={() => choose(node)}>
            <span>{node.displayName}</span><span>{node.serviceTitle} · {node.protocol}</span>
          </Button>)}
          {!matches.length && <p role="status">No matching nodes</p>}
        </div>
      </Panel>
    </div>
  </div>
}
