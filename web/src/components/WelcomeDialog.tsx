// The welcome dialog: shown on a first visit, on whatever page it lands on. Sick! or its ✕
// (or Escape, or the backdrop, the same close) hides it for good, kept in localStorage; so
// does following one of its links.
import { useState } from 'react'
import { Link } from 'react-router'
import Dialog from '../replay/Dialog.tsx'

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
  if (!open) return null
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
        porylabs aims to be the best tool for reviewing your Pokémon TCG games and getting better at
        them. At any point in a game, see everything you could have known, the odds of reaching the
        goal you pick, and the lines that get you there.
      </p>
      <p>
        Read{' '}
        <Link to="/about" onClick={close}>
          About
        </Link>{' '}
        for the features on the way, how the project is built, and how to reach me.
      </p>
      <p>
        Or jump in:{' '}
        <Link to="/replay/new" onClick={close}>
          import one of your PTCG Live games
        </Link>
        , or{' '}
        <Link to="/" onClick={close}>
          open the sample Replay
        </Link>{' '}
        in Your Replays.
      </p>
      <div className="welcome-actions">
        <button type="button" className="primary" onClick={close}>
          Sick!
        </button>
      </div>
    </Dialog>
  )
}
