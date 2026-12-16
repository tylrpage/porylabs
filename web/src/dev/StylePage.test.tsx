// The style tile (/dev/style): light and dark side by side, and a pick changes both tiles.
import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { describe, expect, it } from 'vitest'
import App from '../App.tsx'
import { oklch } from './styleTokens.ts'

describe('the style tile', () => {
  it('shows a light and a dark tile, and a pick applies to both', async () => {
    render(
      <MemoryRouter initialEntries={['/dev/style?corners=slant']}>
        <App />
      </MemoryRouter>,
    )
    const light = await screen.findByRole('region', { name: 'Light' })
    const dark = screen.getByRole('region', { name: 'Dark' })
    expect(light.dataset.corners).toBe('slant')
    expect(dark.dataset.corners).toBe('slant')
    fireEvent.change(screen.getByLabelText('Corners'), { target: { value: 'cut' } })
    expect(light.dataset.corners).toBe('cut')
    expect(dark.dataset.corners).toBe('cut')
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
