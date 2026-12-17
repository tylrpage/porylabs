// The header's theme control: System follows the device; Light and Dark pin a scheme and
// stick across visits.
import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import ThemeSelect from './ThemeSelect.tsx'

afterEach(() => {
  localStorage.clear()
  delete document.documentElement.dataset.theme
})

describe('the theme control', () => {
  it('starts on System, with no scheme pinned', () => {
    render(<ThemeSelect />)
    expect(screen.getByRole('combobox', { name: 'Theme' })).toHaveProperty('value', 'system')
    expect(document.documentElement.dataset.theme).toBeUndefined()
  })

  it('pins Light and remembers it', () => {
    render(<ThemeSelect />)
    fireEvent.change(screen.getByRole('combobox', { name: 'Theme' }), {
      target: { value: 'light' },
    })
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(localStorage.getItem('theme')).toBe('light')
  })

  it('opens on the remembered choice', () => {
    localStorage.setItem('theme', 'dark')
    render(<ThemeSelect />)
    expect(screen.getByRole('combobox', { name: 'Theme' })).toHaveProperty('value', 'dark')
  })

  it('going back to System forgets the choice', () => {
    localStorage.setItem('theme', 'dark')
    document.documentElement.dataset.theme = 'dark'
    render(<ThemeSelect />)
    fireEvent.change(screen.getByRole('combobox', { name: 'Theme' }), {
      target: { value: 'system' },
    })
    expect(document.documentElement.dataset.theme).toBeUndefined()
    expect(localStorage.getItem('theme')).toBeNull()
  })
})
