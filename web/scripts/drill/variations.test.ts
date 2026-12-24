// @vitest-environment node
// An archetype's lists → the counts that its variations let be asked, by hand from the lists
// (docs/decklist-drilling.md, "Which variation").

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { SavedList } from '../decklists/standings.ts'
import { variationTopics } from './variations.ts'

const db = new CardDb(
  JSON.parse(
    readFileSync(new URL('../../public/data/cards.json', import.meta.url), 'utf8'),
  ) as CardData,
)
/** Different lists by their copies of Basic Water Energy. */
const list = (cards: Record<string, number>, n: number): SavedList => ({
  placing: 1,
  archetype: 'Made up',
  cards: Object.entries({ ...cards, 'Basic Water Energy': n + 1 }).map(([name, count]) => ({
    name,
    print: db.cardsByName(name)[0].id,
    count,
  })),
})
const entries = (
  of: (n: number) => Record<string, number>,
  count: number,
  newer: boolean,
  from = 0,
) => Array.from({ length: count }, (_, i) => ({ list: list(of(i), from + i), newer }))
const HO = 'Judge'
const AREA = 'Switch'
/** Most lists play Judge and no Switch; of `without`, all play Switch. */
const deck = (withIt: number, without: number, newer = 10) => [
  ...entries(() => ({ [HO]: 1 }), withIt, false),
  ...entries(() => ({ [AREA]: 3 }), without, false, 200),
  ...entries(() => ({ [HO]: 1 }), newer, true, 400),
  ...entries(() => ({ [AREA]: 3 }), newer, true, 600),
]
const asked = (all: ReturnType<typeof deck>) =>
  variationTopics('Lucario', all, db).map((t) => `${t.otherCard} -> ${t.card} ${t.answers}`)

describe('the variations of a deck', () => {
  it('ask about a card that only the lists without the card shown play, even where most lists play that one', () => {
    // 85 and 15 of 100: a deck fact needs Switch to be 35% less likely than in all the lists, and 15% play it.
    expect(asked(deck(85, 15))).toEqual(['Judge -> Switch 0', 'Switch -> Judge 0'])
    expect(variationTopics('Lucario', deck(85, 15), db)[0].why).toBe(
      'Lucario decks with Judge rarely play Switch: 0% do. Without Judge, 100% play Switch.',
    )
  })

  it('need 15 lists on each side, 10% of all lists to play it, and newer lists that bear it out', () => {
    expect(asked(deck(85, 14))).toEqual([])
    // 15 of 165 play Switch: 9%, though Judge still answers for the other way round.
    expect(asked(deck(150, 15))).toEqual(['Switch -> Judge 0'])
    expect(asked(deck(85, 15, 4))).toEqual([])
    const turned = [
      ...deck(85, 15, 0),
      ...entries(() => ({ [HO]: 1, [AREA]: 3 }), 10, true, 400),
      ...entries(() => ({}), 10, true, 600),
    ]
    expect(asked(turned)).toEqual([])
  })

  it('only count the lists that play the card shown', () => {
    const [topic] = variationTopics('Lucario', deck(85, 15), db)
    expect(topic.ownCount(list({ [HO]: 1 }, 1))).toBe(0)
    expect(topic.ownCount(list({ [AREA]: 3 }, 1))).toBeUndefined()
  })
})
