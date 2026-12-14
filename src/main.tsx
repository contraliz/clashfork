import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'
import { api, isTauri } from './api'
import { TimeoutToast } from './components/TimeoutToast'
import './styles.css'

const timeoutDomain = isTauri && (window as Window & { __CLASHFORK_TIMEOUT__?: string }).__CLASHFORK_TIMEOUT__
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {timeoutDomain
      ? <TimeoutToast domain={timeoutDomain} onFinish={add => void api.finishTimeoutNotice(add)} />
      : <App />}
  </StrictMode>,
)
