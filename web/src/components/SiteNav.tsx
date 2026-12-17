import { NavLink } from 'react-router'

/** The site's page links: in the header, and under the menu bar's ☰ on an open Study. */
export default function SiteNav() {
  return (
    <nav aria-label="Main" className="site-nav">
      <NavLink to="/" end>
        Home
      </NavLink>
      <NavLink to="/deck">Deck</NavLink>
      <NavLink to="/odds">Odds</NavLink>
      <NavLink to="/replay">Replay</NavLink>
      <NavLink to="/about">About</NavLink>
    </nav>
  )
}
