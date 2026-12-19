import { NavLink } from 'react-router'

/** The site's page links: in the header, and under the menu bar's ☰ on an open Replay. */
export default function SiteNav() {
  return (
    <nav aria-label="Main" className="site-nav">
      <NavLink to="/" end>
        Replays
      </NavLink>
      <NavLink to="/about">About</NavLink>
    </nav>
  )
}
