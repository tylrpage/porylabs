import { describe, expect, it } from 'vitest'
import { balancedLayout, rowLayout } from './useBalancedGrid'

const opts = { min: 100, max: 400, gap: 10, label: 30 }

describe('balancedLayout', () => {
  it('lays six prizes 3×2 on a wide space and 2×3 on a tall one', () => {
    expect(balancedLayout(6, 900, 700, opts)).toMatchObject({ columns: 3, rows: 2 })
    expect(balancedLayout(6, 500, 1200, opts)).toMatchObject({ columns: 2, rows: 3 })
  })

  it('keeps rows even: 7 across room for 5 is 4 + 3, not 5 + 2', () => {
    expect(balancedLayout(7, 560, 100, opts)).toMatchObject({ columns: 4, rows: 2 })
  })

  it('keeps six prizes to 3×2 or 2×3 when told to, even on a wide, short space', () => {
    expect(balancedLayout(6, 1400, 300, opts)).toMatchObject({ columns: 6, rows: 1 })
    const prizes = { ...opts, rows: [2, 3] }
    expect(balancedLayout(6, 1400, 300, prizes)).toMatchObject({ columns: 3, rows: 2 })
    expect(balancedLayout(6, 1400, 100, prizes)).toMatchObject({ columns: 3, rows: 2 })
    expect(balancedLayout(6, 300, 2000, prizes)).toMatchObject({ columns: 2, rows: 3 })
    expect(balancedLayout(6, 330, 300, prizes)).toMatchObject({ columns: 2, rows: 3 })
  })
})

describe('rowLayout', () => {
  const opts = { min: 56, max: 200, gap: 10, label: 36 }
  it('keeps every option in one row, as big as the width and height allow', () => {
    // Width-bound: 5 across 900px.
    expect(rowLayout(5, 900, 1000, opts)).toEqual({ columns: 5, rows: 1, width: 172 })
    // Capped at max when there's room; height-bound when there isn't.
    expect(rowLayout(3, 2000, 400, opts).width).toBe(200)
    expect(rowLayout(3, 2000, 250, opts).width).toBeCloseTo((250 - 36) / (337 / 245))
  })
  it('never shrinks a card under min (the row scrolls instead)', () => {
    expect(rowLayout(30, 600, 400, opts)).toEqual({ columns: 30, rows: 1, width: 56 })
  })
})
