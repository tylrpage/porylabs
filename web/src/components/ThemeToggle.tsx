import { useEffect, useId, useState } from 'react'
import Icon from '../replay/Icons.tsx'

// A Light/Dark switch. Until it's flipped the page follows the device's setting
// (`color-scheme: light dark` on :root) and the switch shows that scheme. A flip sets
// `data-theme` on <html>, which pins the scheme, and is kept in localStorage; index.html
// applies it before the first paint so the page doesn't flash.
type Theme = 'light' | 'dark'

const KEY = 'theme'
const DARK_QUERY = '(prefers-color-scheme: dark)'

function pinned(): Theme | null {
  try {
    const value = localStorage.getItem(KEY)
    return value === 'light' || value === 'dark' ? value : null
  } catch {
    return null
  }
}

function device(): Theme {
  return typeof matchMedia === 'function' && matchMedia(DARK_QUERY).matches ? 'dark' : 'light'
}

function apply(theme: Theme) {
  try {
    localStorage.setItem(KEY, theme)
  } catch {
    // Storage blocked: the choice holds for this page only.
  }
  document.documentElement.dataset.theme = theme
}

export default function ThemeToggle() {
  const [choice, setChoice] = useState(pinned)
  const [deviceTheme, setDeviceTheme] = useState(device)

  // While nothing is picked, keep the switch in step with the device's setting.
  useEffect(() => {
    if (choice || typeof matchMedia !== 'function') return
    const query = matchMedia(DARK_QUERY)
    const update = () => setDeviceTheme(query.matches ? 'dark' : 'light')
    query.addEventListener('change', update)
    return () => query.removeEventListener('change', update)
  }, [choice])

  const tip = useId()
  const dark = (choice ?? deviceTheme) === 'dark'
  return (
    <button
      type="button"
      role="switch"
      className="theme-toggle"
      aria-label="Dark theme"
      aria-checked={dark}
      aria-describedby={tip}
      onClick={() => {
        const next = dark ? 'light' : 'dark'
        setChoice(next)
        apply(next)
      }}
    >
      <span className="theme-toggle-thumb cut" aria-hidden="true" />
      <Icon name="sun" />
      <Icon name="moon" />
      <span id={tip} className="hover-tip theme-tip cut floating" aria-hidden="true">
        {dark ? 'Switch to light' : 'Switch to dark'}
      </span>
    </button>
  )
}
