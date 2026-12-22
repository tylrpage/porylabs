// @vitest-environment node
// Made-up older and newer lists of real cards → deck facts (docs/decklist-drilling.md, "Deck
// facts"). The links are planted, so which facts there are is known beforehand. The newest
// tournament is 2026-12-20, so newer lists are those from 2026-12-06 on.

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { SavedList, SavedTournament } from '../decklists/standings.ts'
import { type DeckFact, findFacts } from './facts.ts'

const db = new CardDb(
  JSON.parse(
    readFileSync(new URL('../../public/data/cards.json', import.meta.url), 'utf8'),
  ) as CardData,
)

const OLDER = '2026-11-20'
const NEWER = '2026-12-20'
const on = (date: string, lists: SavedList[]): SavedTournament => ({
  form: 2,
  date: `${date}T18:00:00.000Z`,
  players: lists.length,
  lists,
})
/** A list told apart from the others by its Energy, unless `id` is one already used. A name can
 *  be a print, "Abra TWM-80". */
const list = (id: number, cards: string[], archetype = 'Alakazam'): SavedList => ({
  placing: 1,
  archetype,
  cards: [
    ...cards.map((c) => {
      const [, name, print] = /^(.*?)(?: ([A-Z]+-\d+))?$/.exec(c)!
      return { name, print: print ?? db.cardsByName(name)[0].id, count: 2 }
    }),
    { name: 'Psychic Energy', print: db.cardsByName('Psychic Energy')[0].id, count: id + 1 },
  ],
})
/** `n` different lists, each with the cards `cards` gives for its number. */
const lists = (n: number, from: number, cards: (i: number) => string[], archetype?: string) =>
  Array.from({ length: n }, (_, i) => list(from + i, cards(i), archetype))
/** 60 older lists and 40 newer, made the same way unless `later` says otherwise. */
const field = (cards: (i: number) => string[], later = cards) => [
  on(OLDER, lists(60, 0, cards)),
  on(NEWER, lists(40, 100, later)),
]

const cardsOf = (facts: DeckFact[]) => facts.map((f) => f.cards.map((c) => c.label).toSorted())
const find = (tournaments: SavedTournament[]) => findFacts(tournaments, db).facts

/** A third of the lists play Fezandipiti ex, and only the others Crushing Hammer. */
const APART = (i: number) => (i % 3 ? ['Crushing Hammer'] : ['Fezandipiti ex'])

describe('a deck fact', () => {
  it('is a planted link that newer lists bear out', () => {
    // By hand: 20 of 60 older lists have it, 14 of 40 newer; Crushing Hammer is in 40 and 26.
    const facts = find(field(APART))
    expect(facts).toHaveLength(1)
    expect(facts[0]).toMatchObject({ archetype: 'Alakazam', way: 'apart' })
    const link = facts[0].links.find((l) => l.given.label === 'Fezandipiti ex')!
    expect(link.other.label).toBe('Crushing Hammer')
    expect(link.older).toEqual({ lists: 20, share: 0, of: 60, all: 40 / 60 })
    expect(link.newer).toEqual({ lists: 14, share: 0, of: 40, all: 26 / 40 })
  })

  it('is not one that fails in the newer lists, or that too few of them test', () => {
    const mixed = (i: number) =>
      i % 2 ? ['Crushing Hammer'] : ['Crushing Hammer', 'Fezandipiti ex']
    const failed = findFacts(field(APART, mixed), db)
    expect(failed.facts).toEqual([])
    expect(failed.failed).toBeGreaterThan(0)
    // Nobody plays Fezandipiti ex any more.
    expect(find(field(APART, () => ['Crushing Hammer']))).toEqual([])
  })

  it('is not checked against a newer copy of an older list', () => {
    const older = lists(60, 0, APART)
    expect(find([on(OLDER, older), on(NEWER, older)])).toEqual([])
  })

  it('counts a list copied many times once', () => {
    // One list with Fezandipiti ex, played 30 times: 1 list, not 15 to rest on.
    const others = lists(40, 1, () => ['Crushing Hammer'])
    const copied = Array.from({ length: 30 }, () => list(0, ['Fezandipiti ex']))
    const newer = on(NEWER, lists(40, 100, APART))
    expect(find([on(OLDER, [...others, ...copied]), newer])).toEqual([])
  })

  it('rests on at least 15 lists', () => {
    const some = (n: number) => (i: number) => (i < n ? ['Fezandipiti ex'] : ['Crushing Hammer'])
    expect(find(field(some(14), APART))).toEqual([])
    expect(find(field(some(15), APART))).toHaveLength(1)
  })

  it('changes the odds by 35 points, to 12% or less or 92% or more', () => {
    // 20 lists with Fezandipiti ex, of which `n` play Crushing Hammer, and 40 without, `m`.
    const changed = (n: number, m: number) =>
      find([
        on(
          OLDER,
          lists(60, 0, (i) =>
            i < 20
              ? ['Fezandipiti ex', ...(i < n ? ['Crushing Hammer'] : [])]
              : i - 20 < m
                ? ['Crushing Hammer']
                : [],
          ),
        ),
        on(NEWER, lists(40, 100, APART)),
      ]).filter((f) => f.links.some((l) => l.given.label === 'Fezandipiti ex'))
    expect(changed(2, 40)).toHaveLength(1) // 10%, against 70%
    expect(changed(3, 40)).toHaveLength(0) // 15%
    expect(changed(0, 21)).toHaveLength(1) // 0%, against 35%
    expect(changed(0, 20)).toHaveLength(0) // 0%, against 33%
  })

  it('is within one archetype, and leaves out decks Limitless does not name', () => {
    const t = (name: string) => [
      on(OLDER, lists(60, 0, APART, name)),
      on(NEWER, lists(40, 100, APART, name)),
    ]
    expect(find(t('Other'))).toEqual([])
    // Each card in an archetype of its own: no link within either.
    const split = (i: number) => (i % 2 ? 'Alakazam' : 'Greninja')
    const apart = (n: number, from: number) =>
      Array.from({ length: n }, (_, i) =>
        list(from + i, i % 2 ? ['Crushing Hammer'] : ['Fezandipiti ex'], split(i)),
      )
    expect(find([on(OLDER, apart(120, 0)), on(NEWER, apart(60, 200))])).toEqual([])
  })

  it('counts Dragapult builds together, and no others', () => {
    const builds = (first: string) => {
      const made = (n: number, from: number) =>
        Array.from({ length: n }, (_, i) =>
          list(from + i, APART(i), i % 3 ? first : `${first} Blaziken`),
        )
      return find([on(OLDER, made(120, 0)), on(NEWER, made(60, 200))])
    }
    expect(builds('Dragapult').map((f) => f.archetype)).toEqual(['Dragapult'])
    expect(builds('Greninja')).toEqual([])
  })
})

describe('what is no deck fact', () => {
  it('is an evolution line', () => {
    const line = ['Torchic', 'Combusken', 'Blaziken ex']
    expect(find(field((i) => (i % 3 ? [] : line)))).toEqual([])
  })

  it('is a pair of ACE SPECs', () => {
    expect(find(field((i) => (i % 3 ? ['Unfair Stamp'] : ["Hero's Cape"])))).toEqual([])
  })
})

describe('cards that come together', () => {
  it('are one fact', () => {
    const GROUP = ['Terapagos ex', 'Glass Trumpet', 'Area Zero Underdepths']
    const facts = find(field((i) => (i % 3 ? [] : GROUP)))
    expect(facts.map((f) => f.way)).toEqual(['together'])
    expect(cardsOf(facts)).toEqual([GROUP.toSorted()])
  })

  it('are one fact when one brings the rest, which are also played without it', () => {
    // Terapagos ex in 20 of 60, always with both; each of them alone in 5 more.
    const facts = find(
      field((i) => {
        if (i % 3 === 0) return ['Terapagos ex', 'Glass Trumpet', 'Area Zero Underdepths']
        return i % 12 === 1 ? ['Glass Trumpet'] : i % 12 === 2 ? ['Area Zero Underdepths'] : []
      }),
    )
    expect(cardsOf(facts)).toEqual([['Area Zero Underdepths', 'Glass Trumpet', 'Terapagos ex']])
  })

  it('make one fact with a card they are not played with, told by the last of an evolution line', () => {
    const line = ['Torchic', 'Combusken', 'Blaziken ex']
    const facts = find(field((i) => (i % 3 ? ['Crushing Hammer'] : line)))
    expect(facts).toHaveLength(1)
    expect(new Set(facts[0].links.flatMap((l) => [l.given.label, l.other.label]))).toEqual(
      new Set(['Blaziken ex', 'Crushing Hammer']),
    )
  })
})

describe('a kind of a Pokémon', () => {
  const [USUAL, OTHER] = ['Abra MEG-54', 'Abra TWM-80']

  it('can be what a card brings, one fact though it also rules the other kind out', () => {
    const facts = find(field((i) => (i % 3 ? [USUAL] : [OTHER, 'Fezandipiti ex'])))
    const brings = facts.flatMap((f) => f.links).filter((l) => l.given.label === 'Fezandipiti ex')
    expect(brings.map((l) => [l.other.label, l.other.kind])).toEqual([
      ['Teleporter Abra', 'TWM-80'],
    ])
  })

  it('can be what changes the odds', () => {
    const facts = find(field((i) => (i % 3 ? [USUAL, 'Crushing Hammer'] : [OTHER])))
    const link = facts.flatMap((f) => f.links).find((l) => l.given.kind === 'TWM-80')!
    expect(link.other.label).toBe('Crushing Hammer')
    expect(link.older.share).toBe(0)
  })

  it('is not named where the name says it already', () => {
    // Abra of either kind is never with Crushing Hammer.
    const facts = find(field((i) => (i % 3 ? ['Crushing Hammer'] : [i % 2 ? USUAL : OTHER])))
    expect(facts.flatMap((f) => f.cards).every((c) => c.kind === undefined)).toBe(true)
    expect(facts).toHaveLength(1)
  })
})
