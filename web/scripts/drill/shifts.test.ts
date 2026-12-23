// @vitest-environment node
// An archetype's lists → which cards shift how many of another they play (docs/decklist-drilling.md, "What
// the first questions settle"). The shares are worked out by hand from the made-up lists.

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { SavedList } from '../decklists/standings.ts'
import { shiftFinder, shiftTopics } from './shifts.ts'

const db = new CardDb(
  JSON.parse(
    readFileSync(new URL('../../public/data/cards.json', import.meta.url), 'utf8'),
  ) as CardData,
)
const printOf = (name: string) => db.cardsByName(name)[0].id

/** So many entries of different lists: each plays its own number of Psychic Energy. */
let made = 0
const lists = (n: number, newer: boolean, cards: Record<string, number>) =>
  Array.from({ length: n }, () => {
    const all = Object.entries({ ...cards, 'Psychic Energy': ++made })
    const list: SavedList = {
      placing: 1,
      archetype: 'Dragapult',
      cards: all.map(([name, count]) => ({ name, print: printOf(name), count })),
    }
    return { list, newer }
  })
const whys = (entries: ReturnType<typeof lists>, name = 'Dragapult ex') =>
  shiftFinder(entries, db)(name).map((s) => s.why)

/** 2 Dragapult ex with Blaziken ex and 3 without, in older lists and in newer ones. */
const blaziken = (older: number, newer: number, newerCount = 2) => [
  ...lists(older, false, { 'Blaziken ex': 2, 'Dragapult ex': 2 }),
  ...lists(20, false, { 'Dragapult ex': 3 }),
  ...lists(newer, true, { 'Blaziken ex': 2, 'Dragapult ex': newerCount }),
  ...lists(5, true, { 'Dragapult ex': 3 }),
]

describe('a card that shifts a count', () => {
  it('to fewer', () => {
    expect(whys(blaziken(15, 5))).toEqual([
      'Decks with Blaziken ex play fewer: 100% play 2 or fewer. Without Blaziken ex, 0% play 2 or fewer.',
    ])
  })

  it('to more, the biggest shift first', () => {
    // Terapagos ex: 20 of 20 play 2, against 10 of 40. Judge: 20 of 30, against 10 of 30.
    const half = (newer: boolean) => [
      ...lists(10, newer, { 'Terapagos ex': 1, Judge: 1, 'Meowth ex': 2 }),
      ...lists(10, newer, { 'Terapagos ex': 1, 'Meowth ex': 2 }),
      ...lists(10, newer, { Judge: 1, 'Meowth ex': 2 }),
      ...lists(10, newer, { Judge: 1, 'Meowth ex': 1 }),
      ...lists(20, newer, { 'Meowth ex': 1 }),
    ]
    expect(whys([...half(false), ...half(true)], 'Meowth ex')).toEqual([
      'Decks with Terapagos ex play more: 100% play 2. Without Terapagos ex, 25% play 2.',
      'Decks with Judge play more: 67% play 2. Without Judge, 33% play 2.',
    ])
  })

  it('is told by the last Pokémon of its evolution line', () => {
    const line = { Torchic: 2, Combusken: 1, 'Blaziken ex': 2, 'Dragapult ex': 2 }
    const all = [true, false].flatMap((newer) => [
      ...lists(20, newer, line),
      ...lists(20, newer, { 'Dragapult ex': 3 }),
    ])
    expect(shiftFinder(all, db)('Dragapult ex').map((s) => s.card.name)).toEqual(['Blaziken ex'])
  })

  it('is in 15 older lists or more, and shifts it in 5 newer ones or more too', () => {
    expect(whys(blaziken(14, 5))).toEqual([])
    expect(whys(blaziken(15, 4))).toEqual([])
    expect(whys(blaziken(15, 5, 3))).toEqual([])
  })

  it('is not one that over 80% of the lists play', () => {
    // 80 of 100 play Judge, then 85 of 105.
    const half = (n: number) =>
      [true, false].flatMap((newer) => [
        ...lists(n, newer, { Judge: 1, 'Meowth ex': 2 }),
        ...lists(20, newer, { 'Meowth ex': 1 }),
      ])
    expect(whys(half(80), 'Meowth ex')).toHaveLength(1)
    expect(whys(half(85), 'Meowth ex')).toEqual([])
  })

  it('says "or more" only where some list plays more', () => {
    const all = [...blaziken(15, 5), ...lists(1, false, { 'Dragapult ex': 4 })]
    const more = [true, false].flatMap((newer) => [
      ...lists(20, newer, { Judge: 1, 'Dragapult ex': 3 }),
      ...lists(19, newer, { 'Dragapult ex': 2 }),
      ...lists(1, newer, { 'Dragapult ex': 4 }),
    ])
    expect(whys(all)[0]).toContain('play 2 or fewer')
    expect(whys(more)).toEqual([
      'Decks with Judge play more: 100% play 3 or more. Without Judge, 5% play 3 or more.',
    ])
  })

  it('is not another ACE SPEC, since a deck plays only one (owner, 2026-12-22)', () => {
    const all = [true, false].flatMap((newer) => [
      ...lists(20, newer, { 'Prime Catcher': 1 }),
      ...lists(20, newer, { 'Secret Box': 1 }),
    ])
    expect(whys(all, 'Secret Box')).toEqual([])
  })

  it('is not what the counted Pokémon evolves from or into', () => {
    const all = [true, false].flatMap((newer) => [
      ...lists(20, newer, { Drakloak: 4, 'Dragapult ex': 3 }),
      ...lists(20, newer, { 'Dragapult ex': 1 }),
    ])
    expect(whys(all)).toEqual([])
  })
})

describe('a count question from a shift', () => {
  const topics = (entries: ReturnType<typeof lists>) =>
    shiftTopics('Dragapult', entries, db).filter((t) => t.card === 'Dragapult ex')
  const both = (made: (newer: boolean) => ReturnType<typeof lists>) => [
    ...made(false),
    ...made(true),
  ]

  it('is asked where the count most decks play is wrong beside the card', () => {
    // 19 of 20 with Blaziken ex play 2, and 4 of 40 without it. 37 of all 60 play 3.
    const [topic, ...others] = topics(
      both((newer) => [
        ...lists(19, newer, { 'Blaziken ex': 2, 'Dragapult ex': 2 }),
        ...lists(1, newer, { 'Blaziken ex': 2, 'Dragapult ex': 3 }),
        ...lists(4, newer, { 'Dragapult ex': 2 }),
        ...lists(36, newer, { 'Dragapult ex': 3 }),
      ]),
    )
    expect(others).toEqual([])
    expect(topic).toMatchObject({ otherCard: 'Blaziken ex', answers: [2] })
    expect(topic.why).toBe(
      'Most Dragapult decks play 3 Dragapult ex, but those with Blaziken ex play fewer: 95% play exactly 2. Without Blaziken ex, 10% play exactly 2.',
    )
  })

  it('is not asked where the usual count is right beside it too', () => {
    // With Blaziken ex 2 or 3, and most decks play 3.
    const made = both((newer) => [
      ...lists(12, newer, { 'Blaziken ex': 2, 'Dragapult ex': 2 }),
      ...lists(8, newer, { 'Blaziken ex': 2, 'Dragapult ex': 3 }),
      ...lists(40, newer, { 'Dragapult ex': 3 }),
    ])
    expect(topics(made)).toEqual([])
  })

  it('is one for cards that come together, and none of a card that is then not played', () => {
    const pair = { 'Blaziken ex': 2, Judge: 1 }
    const made = (copies: Record<string, number>) =>
      both((newer) => [
        ...lists(20, newer, { ...pair, ...copies }),
        ...lists(40, newer, { 'Dragapult ex': 3 }),
      ])
    expect(topics(made({ 'Dragapult ex': 2 }))).toHaveLength(1)
    expect(topics(made({}))).toEqual([])
  })
})
