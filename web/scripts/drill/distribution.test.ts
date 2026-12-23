import { describe, expect, it } from 'vitest'
import { countsShown, distributionChart, slopes } from './distribution.ts'

describe('the counts on the chart', () => {
  it('are 0 to 4 for a card, those no list plays at 0', () => {
    const spread = [
      { count: 1, share: 0.9 },
      { count: 3, share: 0.1 },
    ]
    expect(countsShown(spread, true).map((s) => s.share)).toEqual([0, 0.9, 0, 0.1, 0])
  })

  it('go one past those played for Energy, never below 0', () => {
    const counts = (...played: number[]) =>
      countsShown(
        played.map((count) => ({ count, share: 1 / played.length })),
        false,
      ).map((s) => s.count)
    expect(counts(7, 9)).toEqual([6, 7, 8, 9, 10])
    expect(counts(0, 1)).toEqual([0, 1, 2])
  })

  it('leave out an odd Energy list far from the rest', () => {
    const spread = [
      { count: 14, share: 0.4 },
      { count: 15, share: 0.595 },
      { count: 36, share: 0.005 },
    ]
    expect(countsShown(spread, false).map((s) => s.count)).toEqual([13, 14, 15, 16])
  })
})

describe('the curve', () => {
  it('is flat at a peak, a dip and the ends, so it never passes a dot', () => {
    expect(slopes([0, 5, 1, 1, 4])).toEqual([0, 0, 0, 0, 0])
  })

  it('leans by the gentler side where it keeps rising', () => {
    // 2 × 1 × 3 / (1 + 3)
    expect(slopes([0, 1, 4])).toEqual([0, 1.5, 0])
  })
})

describe('the chart', () => {
  const chart = distributionChart(
    [
      { count: 2, share: 0.02 },
      { count: 3, share: 0.28 },
      { count: 4, share: 0.7 },
    ],
    [3, 4],
    true,
    'c1',
  )

  it('says every share, and numbers those of 5% or more', () => {
    expect(chart).toContain('aria-label="Lists that play each count: 2: 2%, 3: 28%, 4: 70%"')
    expect(chart).toContain('<title>2: 2% of lists</title>')
    expect(chart).toContain('>28%</text>')
    expect(chart).not.toContain('>2%</text>')
  })

  it('colours the right counts', () => {
    expect(chart.match(/<g class="right">/g)).toHaveLength(2)
  })
})
