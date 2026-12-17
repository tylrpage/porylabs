import { useState } from 'react'

// System follows the device's light or dark setting (`color-scheme: light dark` on :root);
// Light and Dark set `data-theme` on <html>, which pins the scheme. The choice is kept in
// localStorage, and index.html applies it before the first paint so the page doesn't flash.
type Theme = 'system' | 'light' | 'dark'

const KEY = 'theme'

function stored(): Theme {
  try {
    const value = localStorage.getItem(KEY)
    return value === 'light' || value === 'dark' ? value : 'system'
  } catch {
    return 'system'
  }
}

function apply(theme: Theme) {
  const root = document.documentElement
  try {
    if (theme === 'system') localStorage.removeItem(KEY)
    else localStorage.setItem(KEY, theme)
  } catch {
    // Storage blocked: the choice holds for this page only.
  }
  if (theme === 'system') delete root.dataset.theme
  else root.dataset.theme = theme
}

export default function ThemeSelect() {
  const [theme, setTheme] = useState(stored)
  return (
    <select
      className="theme-select"
      aria-label="Theme"
      value={theme}
      onChange={(e) => {
        const next = e.target.value as Theme
        setTheme(next)
        apply(next)
      }}
    >
      <option value="system">System</option>
      <option value="light">Light</option>
      <option value="dark">Dark</option>
    </select>
  )
}
