// The style tile (/dev/style) and the colour tokens it shows.
import { render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { describe, expect, it } from 'vitest'
import App from '../App.tsx'
import css from '../index.css?raw'
import { oklch, tokens } from './styleTokens.ts'

describe('the style tile', () => {
  it('shows a light and a dark tile', async () => {
    render(
      <MemoryRouter initialEntries={['/dev/style']}>
        <App />
      </MemoryRouter>,
    )
    const light = await screen.findByRole('region', { name: 'Light' })
    const dark = screen.getByRole('region', { name: 'Dark' })
    expect(light.dataset.theme).toBe('light')
    expect(dark.dataset.theme).toBe('dark')
  })
})

describe('the colour tokens', () => {
  it('in index.css are the ones styleTokens.ts derives', () => {
    const light = tokens('light')
    const dark = tokens('dark')
    for (const name of Object.keys(light)) {
      const value =
        light[name] === dark[name] ? light[name] : `light-dark(${light[name]}, ${dark[name]})`
      expect(css).toContain(`${name}: ${value};`)
    }
  })
})

describe('oklch', () => {
  it('keeps a colour sRGB can show as it is', () => {
    expect(oklch(0.5, 0.05, 205)).toBe('oklch(0.5 0.05 205)')
  })

  it('lowers the chroma of a colour sRGB cannot show, keeping the hue', () => {
    // Cyan at mid lightness tops out near 0.09 in sRGB.
    const [, c, h] = oklch(0.55, 0.15, 205).slice(6, -1).split(' ').map(Number)
    expect(c).toBeLessThan(0.15)
    expect(c).toBeGreaterThan(0.05)
    expect(h).toBe(205)
  })
})
