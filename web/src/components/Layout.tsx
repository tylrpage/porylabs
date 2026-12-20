import { useRef } from 'react'
import { Link, Outlet, useLocation, useMatch } from 'react-router'
import Disclaimer from './Disclaimer.tsx'
import SiteNav from './SiteNav.tsx'
import { SiteReportButton, SiteReportProvider } from './SiteReport.tsx'
import ThemeSelect from './ThemeSelect.tsx'
import { useHeaderSplit } from './useHeaderSplit.ts'
import WelcomeDialog from './WelcomeDialog.tsx'
import Wordmark from './Wordmark.tsx'

export default function Layout() {
  // The replay board uses the whole window: full width, and exactly the height under the
  // header, with the footer below the fold.
  const wide = /^\/replay(\/|$)/.test(useLocation().pathname)
  // An open Replay has its menu bar in place of the header (docs/replay-viewer.md).
  const replay = useMatch('/replay/:id')
  const header = !replay || replay.params.id === 'new'
  return (
    <SiteReportProvider>
      <div className={wide ? 'shell wide' : 'shell'}>
        <div className="screen">
          {header && <SiteHeader />}
          <main>
            <Outlet />
          </main>
        </div>
        <footer className="site-footer">
          <Disclaimer />
          <p className="disclaimer">
            <a href="https://github.com/tylrpage/porylabs">Source code</a> under the GNU AGPL v3.0.
          </p>
        </footer>
        <WelcomeDialog />
      </div>
    </SiteReportProvider>
  )
}

function SiteHeader() {
  const bar = useRef<HTMLElement>(null)
  useHeaderSplit(bar, '.site-header .report-button', '.site-header .site-nav')
  return (
    <header className="site-header" ref={bar}>
      <Link to="/" className="brand">
        <Wordmark />
      </Link>
      <SiteReportButton />
      <SiteNav />
      <ThemeSelect />
    </header>
  )
}
