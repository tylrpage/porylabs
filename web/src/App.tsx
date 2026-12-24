import { lazy, Suspense } from 'react'
import { Navigate, Outlet, Route, Routes } from 'react-router'
import Layout from './components/Layout.tsx'
import About from './pages/About.tsx'
import Deck from './pages/Deck.tsx'
import Home from './pages/Home.tsx'
import NotFound from './pages/NotFound.tsx'
import Odds from './pages/Odds.tsx'

// Split off, so only the replay page downloads the WASM solver.
const ReplayPage = lazy(() => import('./pages/Replay.tsx'))

// Debugging pages, linked from nowhere, in production too. Split off, so no other page
// downloads them.
const MapPage = lazy(() => import('./dev/MapPage.tsx'))
const StylePage = lazy(() => import('./dev/StylePage.tsx'))
// While developing only, until it is ready: elsewhere the addresses are a 404, and the built site has none
// of the code.
const Drilling = import.meta.env.DEV ? lazy(() => import('./pages/DecklistDrilling.tsx')) : null
const DrillPage = import.meta.env.DEV ? lazy(() => import('./dev/DrillPage.tsx')) : null

export default function App() {
  return (
    <Routes>
      <Route element={<Layout />}>
        <Route index element={<Home />} />
        <Route path="deck" element={<Deck />} />
        <Route path="odds" element={<Odds />} />
        {/* `/replay` alone goes home, to the list of Replays. */}
        <Route path="replay" element={<Navigate to="/" replace />} />
        {/* The start options (`/replay/new`), a Saved Replay, and a share link. */}
        {['replay/new', 'replay/:id', 's/:link'].map((path) => (
          <Route
            key={path}
            path={path}
            element={
              <Suspense fallback={<p className="muted">Loading…</p>}>
                <ReplayPage />
              </Suspense>
            }
          />
        ))}
        {Drilling && DrillPage && (
          <Route
            element={
              <Suspense fallback={<p className="muted">Loading…</p>}>
                <Outlet />
              </Suspense>
            }
          >
            <Route path="decklist-drilling" element={<Drilling mode="daily" />} />
            <Route path="decklist-drilling/endless" element={<Drilling mode="endless" />} />
            <Route path="dev/decklist-drilling" element={<DrillPage />} />
          </Route>
        )}
        <Route path="about" element={<About />} />
        <Route
          path="dev/map"
          element={
            <Suspense fallback={<p className="muted">Loading…</p>}>
              <MapPage />
            </Suspense>
          }
        />
        <Route
          path="dev/style"
          element={
            <Suspense fallback={<p className="muted">Loading…</p>}>
              <StylePage />
            </Suspense>
          }
        />
        <Route path="*" element={<NotFound />} />
      </Route>
    </Routes>
  )
}
