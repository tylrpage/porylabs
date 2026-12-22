// @vitest-environment node
// Made-up lists + the cards shown → each archetype's odds. Every expected value is worked out by
// hand from docs/decklist-drilling.md and ADR 0016: a list's weight is halved per week of age and
// added up over its plays; showing n of the c copies it plays multiplies it by "c choose n"; a
// copy it doesn't play multiplies it by e^-3 (0.0498).

import { describe, expect, it } from 'vitest'
import type { SavedTournament } from '../decklists/standings.ts'
import { archetypeOdds, candidates, rightAnswers } from './model.ts'

type Made = [archetype: string | null, cards: Record<string, number>]
const on = (date: string, ...lists: Made[]): SavedTournament => ({
  form: 2,
  date: `${date}T18:00:00.000Z`,
  players: lists.length,
  lists: lists.map(([archetype, cards], i) => ({
    placing: i + 1,
    archetype,
    cards: Object.entries(cards).map(([name, count]) => ({ name, print: `T-${name}`, count })),
  })),
})

function odds(tournaments: SavedTournament[], shown: Record<string, number>) {
  const cards = Object.entries(shown).map(([name, count]) => ({ name, count }))
  return Object.fromEntries(
    archetypeOdds(candidates(tournaments), cards).map((o) => [o.archetype, o.odds]),
  )
}

const RED: Made = ['Red', { X: 4, Y: 2 }]
const BLUE: Made = ['Blue', { X: 2, Y: 4 }]
const GREEN: Made = ['Green', { Z: 1 }]

describe("the archetypes' odds", () => {
  it('follow how many copies of the shown cards each list plays', () => {
    const lists = [on('2026-12-20', RED, BLUE)]
    expect(odds(lists, { X: 1 }).Red).toBeCloseTo(4 / 6)
    expect(odds(lists, { X: 1, Y: 1 }).Red).toBeCloseTo(1 / 2)
    // 4 choose 2 = 6 ways, against 2 choose 2 = 1.
    expect(odds(lists, { X: 2 }).Red).toBeCloseTo(6 / 7)
  })

  it('count a list once for every player who played it', () => {
    expect(odds([on('2026-12-20', RED, RED, RED, BLUE)], { X: 1, Y: 1 }).Red).toBeCloseTo(3 / 4)
  })

  it('halve for each week a list is older than the newest tournament', () => {
    const lists = [on('2026-12-13', RED), on('2026-12-20', BLUE)]
    expect(odds(lists, { X: 1, Y: 1 }).Red).toBeCloseTo(1 / 3)
  })

  it('stay above zero for an archetype none of whose lists play a card shown', () => {
    const lists = [on('2026-12-20', RED, GREEN)]
    // Red 0.049787 against Green 1.
    expect(odds(lists, { Z: 1 }).Red).toBeCloseTo(0.047426, 5)
    // Red misses Z (4 × e^-3), Green misses X (1 × e^-3).
    expect(odds(lists, { X: 1, Z: 1 }).Red).toBeCloseTo(4 / 5)
  })

  it('are how often each is played when no list plays any card shown', () => {
    expect(odds([on('2026-12-20', RED, RED, RED, BLUE)], { Q: 1 }).Red).toBeCloseTo(3 / 4)
  })

  it('are shared by the names one list was played under', () => {
    const lists = [on('2026-12-20', RED, RED, RED, ['Crimson', RED[1]])]
    expect(odds(lists, { X: 1 })).toEqual({
      Red: expect.closeTo(0.75),
      Crimson: expect.closeTo(0.25),
    })
  })

  it('add up the kinds and prints of a name', () => {
    const split = on('2026-12-20', RED, BLUE)
    split.lists[0].cards = [
      { name: 'X', print: 'T-1', count: 1 },
      { name: 'X', print: 'T-2', count: 3 },
      { name: 'Y', print: 'T-3', count: 2 },
    ]
    expect(odds([split], { X: 1 }).Red).toBeCloseTo(4 / 6)
  })

  it('leave out Limitless\'s "Other" and lists with no archetype', () => {
    const lists = [on('2026-12-20', RED, ['Other', { X: 4 }], [null, { X: 4 }])]
    expect(odds(lists, { X: 1 })).toEqual({ Red: 1 })
  })

  it('come likeliest first', () => {
    const all = archetypeOdds(candidates([on('2026-12-20', BLUE, RED)]), [{ name: 'X', count: 1 }])
    expect(all.map((o) => o.archetype)).toEqual(['Red', 'Blue'])
  })
})

describe('the right answers', () => {
  const right = (...odds: number[]) =>
    rightAnswers(odds.map((o, i) => ({ archetype: 'ABCDEFGHIJ'[i], odds: o })))
      .map((o) => o.archetype)
      .join('')

  it('are the fewest archetypes holding 80% of the odds', () => {
    expect(right(0.85, 0.09, 0.06)).toBe('A')
    expect(right(0.75, 0.09, 0.08, 0.08)).toBe('AB')
    expect(right(0.8, 0.09, 0.09, 0.02)).toBe('A')
    expect(right(0.4, 0.3, 0.05, 0.05, 0.05, 0.05, 0.05, 0.05)).toBe('ABCD')
  })

  it('and any other at 10% or more', () => {
    // Meowth ex and Energy Switch, from the spec: either is right.
    expect(right(0.62, 0.3, 0.08)).toBe('AB')
    expect(right(0.85, 0.1, 0.05)).toBe('AB')
    expect(right(0.6, 0.2, 0.1, 0.1)).toBe('ABCD')
  })
})
