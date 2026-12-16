import { useCallback, useEffect, useState } from 'react'
import { api, emptySnapshot, subscribeErrors, subscribeSnapshots, subscribeTimeouts, type TimeoutDomain } from './api'
import { TimeoutToast } from './components/TimeoutToast'
import { UpdateNotice } from './components/UpdateNotice'
import { Sidebar, type Page } from './components/Sidebar'
import { Titlebar } from './components/Titlebar'
import { Banner } from './components/ui'
import { useRateRecorder } from './lib/rateRecorder'
import { ConnectionsPage } from './pages/ConnectionsPage'
import { DashboardPage } from './pages/DashboardPage'
import { LogsPage } from './pages/LogsPage'
import { NodesPage } from './pages/NodesPage'
import { RulesetsPage, useRuleDrafts } from './pages/RulesetsPage'
import { SettingsPage } from './pages/SettingsPage'
import type { Snapshot } from './types'

const pageTitles: Record<Page, string> = {
  dashboard: 'Dashboard',
  nodes: 'Nodes',
  rulesets: 'Rulesets',
  connections: 'Live Connections',
  logs: 'Logs',
  settings: 'Settings',
}

function App() {
  const [page, setPage] = useState<Page>('dashboard')
  const [snapshot, setSnapshot] = useState<Snapshot>(() => emptySnapshot())
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [dismissedUpdate, setDismissedUpdate] = useState<string | null>(null)
  const update = snapshot.runtime.availableUpdate
  const updateKey = update && `${update.version}:${update.phase}`
  const ruleDrafts = useRuleDrafts()
  const [preview, setPreview] = useState<TimeoutDomain | null>(null)
  const { select, setTimeoutRequest } = ruleDrafts
  const addTimeoutDomain = useCallback((notice: TimeoutDomain) => {
    select(notice.rulesetId)
    setTimeoutRequest(notice)
    setPage('rulesets')
  }, [select, setTimeoutRequest])
  useEffect(() => {
    const subscription = subscribeTimeouts(addTimeoutDomain, setPreview)
    return () => { void subscription.then(stop => stop?.()) }
  }, [addTimeoutDomain])
  useEffect(() => {
    if (!preview) return
    if (!snapshot.state.timeoutNotifications || !snapshot.runtime.vpnActive) {
      setPreview(null)
      return
    }
    const timer = window.setTimeout(() => setPreview(null), 10000)
    return () => window.clearTimeout(timer)
  }, [preview, snapshot.state.timeoutNotifications, snapshot.runtime.vpnActive])
  useRateRecorder(snapshot.runtime.vpnActive)

  const reload = useCallback(async () => {
    try {
      const next = await api.getSnapshot()
      setSnapshot(next)
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'The Clashfork backend is unavailable.')
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void reload()
    let unlistenSnapshot: (() => void) | null = null
    let unlistenError: (() => void) | null = null
    void subscribeSnapshots((next) => {
      setSnapshot(next)
      setLoading(false)
    }).then((unlisten) => {
      unlistenSnapshot = unlisten
    })
    void subscribeErrors((message) => {
      setError(message)
      void reload()
    }).then((unlisten) => {
      unlistenError = unlisten
    })
    return () => {
      unlistenSnapshot?.()
      unlistenError?.()
    }
  }, [reload])

  const reportError = useCallback((caught: unknown) => {
    setError(caught instanceof Error ? caught.message : String(caught))
  }, [])

  const updateSnapshot = useCallback((next: Snapshot) => {
    setSnapshot(next)
    setError(null)
  }, [])

  const activePage = {
    dashboard: (
      <DashboardPage
        snapshot={snapshot}
        onSnapshot={updateSnapshot}
        onError={reportError}
      />
    ),
    nodes: (
      <NodesPage snapshot={snapshot} onSnapshot={updateSnapshot} onError={reportError} />
    ),
    rulesets: (
      <RulesetsPage editor={ruleDrafts} snapshot={snapshot} onSnapshot={updateSnapshot} onError={reportError} />
    ),
    connections: <ConnectionsPage snapshot={snapshot} />,
    logs: (
      <LogsPage snapshot={snapshot} onSnapshot={updateSnapshot} onError={reportError} />
    ),
    settings: (
      <SettingsPage snapshot={snapshot} onSnapshot={updateSnapshot} onError={reportError}
        showUpdate={updateKey === dismissedUpdate} />
    ),
  }[page]

  return (
    <div className="app-shell">
      <Titlebar />
      <Sidebar page={page} onNavigate={setPage} runtime={snapshot.runtime} />
      <main className="main" aria-label={pageTitles[page]}>
        {error ? (
          <Banner onDismiss={() => setError(null)}>
            <span>{error}</span>
          </Banner>
        ) : null}
        {loading ? <div className="loading-shell" aria-label="Loading Clashfork" /> : null}
        <div className={loading ? 'page is-loading' : 'page'}>{activePage}</div>
      </main>
      {update && updateKey !== dismissedUpdate && (
        <UpdateNotice key={update.version} update={update} onSnapshot={setSnapshot}
          onError={reportError} onDismiss={() => setDismissedUpdate(updateKey)} />
      )}
      {import.meta.env.DEV && preview && <div className="timeout-preview">
        <TimeoutToast domain={preview.domain} onFinish={add => {
          setPreview(null)
          if (add) addTimeoutDomain(preview)
        }} />
      </div>}
    </div>
  )
}

export default App
