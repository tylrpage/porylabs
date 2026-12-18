// The header's theme control: Light or Dark. With nothing picked yet the page follows the
// device and the control shows the device's scheme; a pick sticks across visits.
import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import ThemeSelect from './ThemeSelect.tsx'

function deviceScheme(dark: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: query === '(prefers-color-scheme: dark)' && dark,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  }))
}

afterEach(() => {
  localStorage.clear()
  delete document.documentElement.dataset.theme
  vi.unstubAllGlobals()
})

describe('the theme control', () => {
  it('offers only Light and Dark', () => {
    render(<ThemeSelect />)
    const options = screen.getAllByRole('option').map((o) => o.textContent)
    expect(options).toEqual(['Light', 'Dark'])
  })

  it('with nothing picked, shows the device scheme and pins nothing', () => {
    deviceScheme(true)
    render(<ThemeSelect />)
    expect(screen.getByRole('combobox', { name: 'Theme' })).toHaveProperty('value', 'dark')
    expect(document.documentElement.dataset.theme).toBeUndefined()
    expect(localStorage.getItem('theme')).toBeNull()
  })

  it('pins Light and remembers it', () => {
    deviceScheme(true)
    render(<ThemeSelect />)
    fireEvent.change(screen.getByRole('combobox', { name: 'Theme' }), {
      target: { value: 'light' },
    })
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(localStorage.getItem('theme')).toBe('light')
  })

  it('opens on the remembered choice, over the device scheme', () => {
    deviceScheme(false)
    localStorage.setItem('theme', 'dark')
    render(<ThemeSelect />)
    expect(screen.getByRole('combobox', { name: 'Theme' })).toHaveProperty('value', 'dark')
  })
})
