import { useState } from 'react'
import { api } from '../api'
import { UpdateNotice } from '../components/UpdateNotice'
import { Button, PageHeader, Panel, PanelHeading, Toggle } from '../components/ui'
import type { Snapshot } from '../types'

export function SettingsPage({
  snapshot,
  showUpdate,
  onSnapshot,
  onError,
}: {
  snapshot: Snapshot
  showUpdate: boolean
  onSnapshot: (snapshot: Snapshot) => void
  onError: (error: unknown) => void
}) {
  const [busy, setBusy] = useState<string | null>(null)
  const { state, runtime } = snapshot

  const run = async (key: string, action: () => Promise<Snapshot>) => {
    setBusy(key)
    try {
      onSnapshot(await action())
    } catch (error) {
      onError(error)
    } finally {
      setBusy(null)
    }
  }

  return (
    <div className="settings-page">
      <PageHeader title="Settings" />
      {showUpdate && runtime.availableUpdate && (
        <UpdateNotice update={runtime.availableUpdate} onSnapshot={onSnapshot} onError={onError} />
      )}

      <Panel aria-labelledby="settings-routing-heading">
        <PanelHeading
          id="settings-routing-heading"
          title="Routing"
          description="Applies to every VPN connection."
        />
        <div className="setting-row">
          <div className="setting-copy">
            <strong>Sniff hostnames</strong>
            <p className="field-hint">
              Recover hostnames from TLS, HTTP, and QUIC so domain rules match even when DNS
              bypasses Clashfork. Turn it off only if an app misbehaves with sniffing enabled.
            </p>
          </div>
          <Toggle
            label="Sniff hostnames"
            checked={state.sniffing}
            disabled={busy !== null}
            onChange={(enabled) => void run('sniffing', () => api.setSniffing(enabled))}
          />
        </div>
        <div className="setting-row">
          <div className="setting-copy">
            <strong>Site timeout notifications</strong>
            <p className="field-hint">
              In Rule mode, show a desktop notification when a domain routed by Everything else
              times out. Choose Add to rule to review it before saving.
            </p>
          </div>
          <Toggle label="Site timeout notifications" checked={state.timeoutNotifications}
            disabled={busy !== null}
            onChange={enabled => void run('timeouts', () => api.setTimeoutNotifications(enabled))} />
        </div>
      </Panel>

      <Panel aria-labelledby="settings-service-heading">
        <PanelHeading
          id="settings-service-heading"
          title="TUN service"
          description={
            runtime.serviceAvailable
              ? 'The protected service is installed and reachable.'
              : runtime.serviceMessage ?? 'The protected service is not available.'
          }
          actions={
            <Button
              variant={runtime.serviceAvailable ? 'secondary' : 'primary'}
              busy={busy === 'service'}
              disabled={busy !== null}
              onClick={() => void run('service', () => api.ensureService())}
            >
              {runtime.serviceAvailable ? 'Repair service' : 'Install service'}
            </Button>
          }
        />
      </Panel>
    </div>
  )
}
