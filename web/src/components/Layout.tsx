import { useRef, useState } from 'react'
import { Link, Outlet, useLocation, useMatch } from 'react-router'
import Disclaimer from './Disclaimer.tsx'
import { DISCORD_INVITE } from './discord.ts'
import DiscordLink from './DiscordLink.tsx'
import { PlainPageContext } from './plainPage.ts'
import SiteNav from './SiteNav.tsx'
import { SiteReportButton, SiteReportProvider } from './SiteReport.tsx'
import ThemeToggle from './ThemeToggle.tsx'
import { useHeaderSplit } from './useHeaderSplit.ts'
import WelcomeDialog from './WelcomeDialog.tsx'
import Wordmark from './Wordmark.tsx'

export default function Layout() {
  // The replay board uses the whole window: full width, and exactly the height under the
  // header, with the footer below the fold.
  // A page there that shows no Replay asks for the plain page instead (plainPage.ts).
  const [plain, setPlain] = useState(false)
  const { pathname } = useLocation()
  const wide = !plain && /^\/replay(\/|$)/.test(pathname)
  // An open Replay has its menu bar in place of the header (docs/replay-viewer.md).
  const replay = useMatch('/replay/:id')
  const header = plain || !replay || replay.params.id === 'new'
  return (
    <PlainPageContext value={setPlain}>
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
              <a href="https://github.com/tylrpage/porylabs">Source code</a> under the GNU AGPL
              v3.0. <a href={DISCORD_INVITE}>Join our Discord</a>.
            </p>
          </footer>
          <WelcomeDialog />
        </div>
      </SiteReportProvider>
    </PlainPageContext>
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
      <DiscordLink />
      <SiteReportButton />
      <SiteNav />
      <ThemeToggle />
    </header>
  )
}
