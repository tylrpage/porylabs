import { NavLink } from 'react-router'

/** The site's page links: in the header, and under the menu bar's ☰ on an open Study. */
export default function SiteNav() {
  return (
    <nav aria-label="Main" className="site-nav">
      <NavLink to="/" end>
        Studies
      </NavLink>
      <NavLink to="/about">About</NavLink>
    </nav>
  )
}
