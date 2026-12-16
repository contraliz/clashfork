import { useState } from 'react'
import { api } from '../api'
import type { AppUpdate, Snapshot } from '../types'
import { Button, IconButton, Panel, PanelHeading } from './ui'

const descriptions: Record<AppUpdate['phase'], string> = {
  available: 'Keep using Clashfork while the update downloads.',
  downloading: 'Downloading and verifying the update…',
  downloadFailed: 'Could not download or verify the update. Try again.',
  ready: 'Save any edits. Restarting will disconnect the VPN.',
  installing: 'Applying the update. Approve any system prompt to continue.',
  installFailed: 'Installation did not finish. Restart to try again.',
  stopFailed: 'Could not confirm the VPN stopped. Check the service and try again.',
}

export function UpdateNotice({ update, onSnapshot, onError, onDismiss }: {
  update: AppUpdate
  onSnapshot: (snapshot: Snapshot) => void
  onError: (error: unknown) => void
  onDismiss?: () => void
}) {
  const [pending, setPending] = useState(false)
  const { version, phase } = update
  const installing = phase === 'installing'
  const restart = ['ready', 'stopFailed', 'installFailed'].includes(phase)
  const busy = pending || installing || phase === 'downloading'
  const title = installing ? 'Installing' : restart ? 'Ready to install' : 'Update available'

  async function run() {
    setPending(true)
    try {
      onSnapshot(await (restart ? api.restartForUpdate() : api.downloadUpdate()))
    } catch (error) {
      onError(error)
    } finally {
      setPending(false)
    }
  }

  return (
    <Panel className={onDismiss ? 'update-notice update-toast' : 'update-notice'}
      role="status" aria-label="Clashfork update">
      <PanelHeading
        title={`${title} · v${version}`}
        description={descriptions[phase]}
        actions={<>
          {onDismiss && restart && <Button variant="quiet" disabled={busy} onClick={onDismiss}>Later</Button>}
          <Button variant="primary" busy={busy} onClick={() => void run()}>
            {installing ? 'Installing' : restart ? 'Restart now' : phase === 'downloadFailed' ? 'Retry' : 'Update'}
          </Button>
          {onDismiss && !restart && !installing && (
            <IconButton label="Dismiss update" icon="close" onClick={onDismiss} />
          )}
        </>}
      />
    </Panel>
  )
}
