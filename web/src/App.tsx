import { lazy, Suspense } from 'react'
import { Route, Routes } from 'react-router'
import Layout from './components/Layout.tsx'
import About from './pages/About.tsx'
import Deck from './pages/Deck.tsx'
import Home from './pages/Home.tsx'
import NotFound from './pages/NotFound.tsx'
import Odds from './pages/Odds.tsx'

// Split off, so only the replay page downloads the WASM solver.
const Replay = lazy(() => import('./pages/Replay.tsx'))

// Dev-only pages, linked from nowhere: in a production build `import.meta.env.DEV` is false, so
// Vite drops the import and its chunk, and the path is Page not found.
const MapPage = import.meta.env.DEV ? lazy(() => import('./dev/MapPage.tsx')) : null

export default function App() {
  return (
    <Routes>
      <Route element={<Layout />}>
        <Route index element={<Home />} />
        <Route path="deck" element={<Deck />} />
        <Route path="odds" element={<Odds />} />
        <Route
          path="replay"
          element={
            <Suspense fallback={<p className="muted">Loading…</p>}>
              <Replay />
            </Suspense>
          }
        />
        <Route path="about" element={<About />} />
        {import.meta.env.DEV && MapPage && (
          <Route
            path="dev/map"
            element={
              <Suspense fallback={<p className="muted">Loading…</p>}>
                <MapPage />
              </Suspense>
            }
          />
        )}
        <Route path="*" element={<NotFound />} />
      </Route>
    </Routes>
  )
}
