import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.tsx'
import { PenApp } from './pen/PenApp.tsx'
import { AdminEntry } from './components/admin/AdminEntry.tsx'
import { ErrorBoundary, RootFailure } from './components/ui/ErrorBoundary.tsx'
import { lockPageScroll } from './lib/pageScroll.ts'
import { WINDOW_ROLE } from './platform/host.ts'

lockPageScroll(document)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ErrorBoundary where="Curvyo" fallback={(error) => <RootFailure error={error} />}>
    {/* The pen window is the same bundle opened as `?window=pen` (ADR 0096 A10). */}
    {WINDOW_ROLE === 'pen' ? <PenApp /> : <AdminEntry editor={<App />} />}
    </ErrorBoundary>
  </StrictMode>,
)
