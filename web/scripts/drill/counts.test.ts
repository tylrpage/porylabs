// @vitest-environment node
// Seam 1: the counts of a card over an archetype's lists → the right counts, or "don't ask". The
// rule is docs/decklist-drilling.md's ("Which answers are right", counts): the narrowest run of
// counts that 80% of the lists play.

import { describe, expect, it } from 'vitest'
import { MOST_CARD_COUNTS, MOST_ENERGY_COUNTS, rightCounts } from './counts.ts'

/** `{ 3: 85 }` is 85 lists that play 3. */
const lists = (spread: Record<number, number>) =>
  Object.entries(spread).flatMap(([count, n]) => Array.from({ length: n }, () => Number(count)))
const card = (spread: Record<number, number>) => rightCounts(lists(spread), MOST_CARD_COUNTS)
const energy = (spread: Record<number, number>) => rightCounts(lists(spread), MOST_ENERGY_COUNTS)

describe('the right counts', () => {
  it('are one count when 80% of the lists play it', () => {
    expect(card({ 2: 10, 3: 80, 4: 10 })).toEqual({ counts: [3], share: 0.8 })
  })

  it('are the narrowest run that holds 80%', () => {
    expect(card({ 1: 2, 2: 40, 3: 58 })).toEqual({ counts: [2, 3], share: 0.98 })
    expect(energy({ 6: 30, 7: 30, 8: 30, 9: 10 })).toEqual({ counts: [6, 7, 8], share: 0.9 })
  })

  it('are the run holding more when two are as narrow', () => {
    // 1 or 2 holds 80%, 2 or 3 holds 90%.
    expect(card({ 1: 10, 2: 70, 3: 20 })).toEqual({ counts: [2, 3], share: 0.9 })
  })

  it('are also the count next to them that 15% play, or 5% where the usual count is 6 or more (owner, 2026-12-24)', () => {
    // Boss's Orders in Alakazam Dudunsparce, and Metal Energy in Mega Excadrill.
    expect(card({ 1: 1, 2: 82, 3: 17 })).toEqual({ counts: [2, 3], share: expect.closeTo(0.99) })
    expect(card({ 2: 86, 3: 14 })).toMatchObject({ counts: [2] })
    expect(energy({ 14: 2, 15: 15, 16: 72, 17: 9, 18: 2 })).toMatchObject({ counts: [15, 16, 17] })
    expect(energy({ 5: 5, 4: 78, 3: 17 })).toMatchObject({ counts: [3, 4] })
    // Never wider than is asked, nor 0 beside more.
    expect(energy({ 6: 17, 7: 52, 8: 17, 9: 14 })).toMatchObject({ counts: [6, 7, 8] })
    expect(card({ 0: 18, 1: 82 })).toMatchObject({ counts: [1] })
  })

  it('are not a count that fewer play than that, even to make up the 80% (owner, 2026-12-24)', () => {
    // Night Stretcher in Mega Venusaur: 2 alone is just under 80%.
    expect(card({ 0: 6, 1: 12, 2: 78, 3: 4 })).toEqual({ counts: [2], share: expect.closeTo(0.78) })
    expect(card({ 1: 16, 2: 78, 3: 6 })).toMatchObject({ counts: [1, 2] })
    // Nor 0, so the rest can be asked.
    expect(card({ 0: 13, 1: 78, 2: 9 })).toMatchObject({ counts: [1] })
    // From 6 up, 5% is enough.
    expect(energy({ 6: 4, 7: 78, 8: 6, 9: 12 })).toMatchObject({ counts: [7, 8, 9] })
  })

  it('are not asked when the run is wider than 2 for a card, 3 for basic Energy', () => {
    expect(card({ 1: 30, 2: 40, 3: 30 })).toBeUndefined()
    expect(energy({ 1: 30, 2: 40, 3: 30 })).toEqual({ counts: [1, 2, 3], share: 1 })
    expect(energy({ 5: 25, 6: 25, 7: 25, 8: 25 })).toBeUndefined()
  })

  it('count a number no list plays in the width', () => {
    // 1 to 3 is three counts wide, though nobody plays 2.
    expect(card({ 1: 50, 3: 50 })).toBeUndefined()
  })

  it('are not asked when they hold both 0 and more', () => {
    expect(card({ 0: 50, 1: 50 })).toBeUndefined()
    expect(card({ 0: 15, 1: 85 })).toEqual({ counts: [1], share: 0.85 })
    expect(card({ 0: 90, 1: 10 })).toEqual({ counts: [0], share: 0.9 })
  })

  it('are not asked of no lists', () => {
    expect(card({})).toBeUndefined()
  })
})
