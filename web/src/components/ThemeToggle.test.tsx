// The header's theme control: a Dark theme switch. With nothing picked yet the page follows
// the device and the switch shows the device's scheme; a flip sticks across visits.
import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import ThemeToggle from './ThemeToggle.tsx'

function deviceScheme(dark: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: query === '(prefers-color-scheme: dark)' && dark,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  }))
}

const toggle = () => screen.getByRole('switch', { name: 'Dark theme' })

afterEach(() => {
  localStorage.clear()
  delete document.documentElement.dataset.theme
  vi.unstubAllGlobals()
})

describe('the theme toggle', () => {
  it('with nothing picked, shows the device scheme and pins nothing', () => {
    deviceScheme(true)
    render(<ThemeToggle />)
    expect(toggle()).toHaveAttribute('aria-checked', 'true')
    expect(document.documentElement.dataset.theme).toBeUndefined()
    expect(localStorage.getItem('theme')).toBeNull()
  })

  it('flips to Light from a dark device and remembers it', () => {
    deviceScheme(true)
    render(<ThemeToggle />)
    fireEvent.click(toggle())
    expect(toggle()).toHaveAttribute('aria-checked', 'false')
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(localStorage.getItem('theme')).toBe('light')
  })

  it('flips back to Dark', () => {
    deviceScheme(false)
    render(<ThemeToggle />)
    fireEvent.click(toggle())
    expect(document.documentElement.dataset.theme).toBe('dark')
    fireEvent.click(toggle())
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(localStorage.getItem('theme')).toBe('light')
  })

  it('opens on the remembered choice, over the device scheme', () => {
    deviceScheme(false)
    localStorage.setItem('theme', 'dark')
    render(<ThemeToggle />)
    expect(toggle()).toHaveAttribute('aria-checked', 'true')
  })
})
