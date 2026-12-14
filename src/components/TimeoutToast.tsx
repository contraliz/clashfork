import { Button, IconButton, Panel } from './ui'

export function TimeoutToast({ domain, onFinish }: { domain: string; onFinish: (add: boolean) => void }) {
  return <Panel className="timeout-toast" role="status" aria-label="Site timeout">
    <div className="timeout-header">
      <strong>Connection timed out</strong>
      <IconButton label="Dismiss notification" icon="close" onClick={() => onFinish(false)} />
    </div>
    <div className="timeout-domain" title={domain}>{domain}</div>
    <Button variant="primary" onClick={() => onFinish(true)}>Add to rule</Button>
  </Panel>
}
