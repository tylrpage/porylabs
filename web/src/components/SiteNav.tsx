import { NavLink } from 'react-router'

/** The site's page links: in the header, and under the menu bar's ☰ on an open Replay. */
export default function SiteNav() {
  return (
    <nav aria-label="Main" className="site-nav">
      <NavLink to="/" end>
        Replays
      </NavLink>
      {/* Shown while developing only, until the page is ready. */}
      {import.meta.env.DEV && <NavLink to="/decklist-drilling">Decklist drilling</NavLink>}
      <NavLink to="/about">About</NavLink>
    </nav>
  )
}
