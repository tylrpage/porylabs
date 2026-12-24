import { describe, expect, it } from 'vitest'
import { sourceText } from './source.ts'

describe('where the questions come from', () => {
  it('says how many lists and from when, with both years where they differ', () => {
    const source = { lists: 9429, tournaments: 46, from: '2026-11-07', to: '2026-12-22' }
    expect(sourceText(source)).toBe(
      'Based on 9,429 decklists from 46 online tournaments on Limitless, November 7 to December 22, 2026.',
    )
    expect(sourceText({ ...source, to: '2027-01-04' })).toContain(
      'November 7, 2026 to January 4, 2027.',
    )
  })
})
