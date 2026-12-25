// The welcome dialog: shown on a first visit, on whatever page it lands on, but never on decklist
// drilling, where it waits for the first other page (owner, 2026-12-24). Sick or its ✕
// (or Escape, or the backdrop, the same close) hides it for good, kept in localStorage; so
// does following one of its links.
import { useState } from 'react'
import { Link, useLocation } from 'react-router'
import Dialog from '../replay/Dialog.tsx'
import DiscordLink from './DiscordLink.tsx'
import Wordmark from './Wordmark.tsx'

export const WELCOMED_KEY = 'welcomed'

function welcomed(): boolean {
  try {
    return localStorage.getItem(WELCOMED_KEY) !== null
  } catch {
    // Storage blocked: showing it on every visit would nag, so don't show it at all.
    return true
  }
}

export default function WelcomeDialog() {
  const [open, setOpen] = useState(() => !welcomed())
  const { pathname } = useLocation()
  if (!open || /^(\/dev)?\/decklist-drilling(\/|$)/.test(pathname)) return null
  const close = () => {
    try {
      localStorage.setItem(WELCOMED_KEY, '1')
    } catch {
      // Storage blocked: it stays closed for this page only.
    }
    setOpen(false)
  }
  return (
    <Dialog label="Welcome!" className="welcome" onClose={close}>
      <h2>Welcome!</h2>
      <p>
        <span className="brand inline">
          <Wordmark />
        </span>{' '}
        aims to provide you with the best tools possible to review your matches and help you
        improve. Our replay viewer lets you:
      </p>
      <ul>
        <li>Identify and annotate critical moments</li>
        <li>See what public and inferred knowledge was available at each step</li>
        <li>Calculate lines towards desired plays (work in progress)</li>
      </ul>
      <p>Jump in by opening our sample replay, or importing your own.</p>
      <p>
        Or read the{' '}
        <Link to="/about" onClick={close}>
          About
        </Link>{' '}
        page to learn more about the site.
      </p>
      <div className="welcome-actions">
        <DiscordLink withText onClick={close} />
        <button type="button" className="primary" onClick={close}>
          Sick
        </button>
      </div>
    </Dialog>
  )
}
