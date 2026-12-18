import { useEffect, useState } from 'react'

// Light or Dark. Until one is picked the page follows the device's setting
// (`color-scheme: light dark` on :root) and the control shows that scheme. A pick sets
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

export default function ThemeSelect() {
  const [choice, setChoice] = useState(pinned)
  const [deviceTheme, setDeviceTheme] = useState(device)

  // While nothing is picked, keep the control in step with the device's setting.
  useEffect(() => {
    if (choice || typeof matchMedia !== 'function') return
    const query = matchMedia(DARK_QUERY)
    const update = () => setDeviceTheme(query.matches ? 'dark' : 'light')
    query.addEventListener('change', update)
    return () => query.removeEventListener('change', update)
  }, [choice])

  return (
    <select
      className="theme-select"
      aria-label="Theme"
      value={choice ?? deviceTheme}
      onChange={(e) => {
        const next = e.target.value as Theme
        setChoice(next)
        apply(next)
      }}
    >
      <option value="light">Light</option>
      <option value="dark">Dark</option>
    </select>
  )
}
