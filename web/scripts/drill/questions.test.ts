// @vitest-environment node
// Made-up lists of real cards + a seed → drill questions. The rules come from
// docs/decklist-drilling.md ("Which cards are shown", "Which answers are right"); what each made-up
// field of decks can be asked is worked out by hand beside it.

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { SavedList, SavedTournament } from '../decklists/standings.ts'
import { writeQuestions } from './questions.ts'

const db = new CardDb(
  JSON.parse(
    readFileSync(new URL('../../public/data/cards.json', import.meta.url), 'utf8'),
  ) as CardData,
)
const printOf = (name: string) => {
  const card = db.cardsByName(name)[0]
  if (!card) throw new Error(`no card named ${name}`)
  return card.id
}

const list = (archetype: string | null, cards: Record<string, number>): SavedList => ({
  placing: 1,
  archetype,
  cards: Object.entries(cards).map(([name, count]) => ({ name, print: printOf(name), count })),
})
const times = (n: number, l: SavedList) => Array.from({ length: n }, () => l)
const on = (date: string, ...lists: SavedList[]): SavedTournament => ({
  form: 2,
  date: `${date}T18:00:00.000Z`,
  players: lists.length,
  lists,
})

// Four decks played equally, the same but for four copies of one Item each. Without that Item
// each is at 25%, so all four would be right: one too many. With it that deck is at
// 4 / (4 + 3 × 0.0498) = 96%: one right answer.
const OWN = ['Ultra Ball', 'Poké Pad', 'Buddy-Buddy Poffin', 'Night Stretcher']
const SHARED = {
  Dreepy: 4,
  Duskull: 4,
  'Fezandipiti ex': 1,
  "Boss's Orders": 4,
  Crispin: 4,
  'Rare Candy': 4,
  Switch: 4,
  'Fire Energy': 10,
  'Psychic Energy': 10,
}
const FOUR = [
  on(
    '2026-12-20',
    ...OWN.flatMap((own, i) => times(60, list(`Deck ${i}`, { ...SHARED, [own]: 4 }))),
  ),
]
const four = writeQuestions(FOUR, db, { seed: 1, count: 100 })

const names = (q: { cards: { name: string }[] }) => q.cards.map((c) => c.name)

describe('the cards shown', () => {
  it('are 3 to 10, with a Basic Pokémon', () => {
    expect(four).toHaveLength(100)
    for (const q of four) {
      expect(q.cards.length).toBeGreaterThanOrEqual(3)
      expect(q.cards.length).toBeLessThanOrEqual(10)
      expect(new Set(names(q)).size).toBe(q.cards.length)
      expect(names(q).some((n) => ['Dreepy', 'Duskull', 'Fezandipiti ex'].includes(n))).toBe(true)
    }
  })

  it('stop at the first count where the question can be asked', () => {
    for (const q of four) {
      const own = names(q).findIndex((n) => OWN.includes(n))
      expect(own).toBeGreaterThanOrEqual(0)
      if (q.cards.length > 3) expect(own).toBe(q.cards.length - 1)
    }
    expect(four.some((q) => q.cards.length > 3)).toBe(true)
  })

  it('never show more copies than the list plays, and show some more than once', () => {
    for (const { cards } of four)
      for (const { name, count } of cards)
        expect(count).toBeLessThanOrEqual(
          { ...SHARED, 'Basic Fire Energy': 10, 'Basic Psychic Energy': 10 }[name] ?? 4,
        )
    expect(four.some((q) => q.cards.some((c) => c.count > 1))).toBe(true)
  })

  it('include an evolved Pokémon only with what it evolves from, or its Basic and Rare Candy', () => {
    const line = { Dreepy: 4, 'Dragapult ex': 4, 'Rare Candy': 2, 'Ultra Ball': 1 }
    const questions = writeQuestions(
      [
        on(
          '2026-12-20',
          ...times(60, list('Stage 1', { ...line, Drakloak: 4 })),
          ...times(60, list('Candy', { ...line, Duskull: 1 })),
        ),
      ],
      db,
      { seed: 1, count: 60 },
    )
    let byStage1 = 0
    let byCandy = 0
    for (const q of questions) {
      const has = (name: string) => names(q).includes(name)
      if (has('Drakloak')) expect(has('Dreepy')).toBe(true)
      if (!has('Dragapult ex')) continue
      if (has('Drakloak')) byStage1++
      else {
        expect(has('Dreepy') && has('Rare Candy')).toBe(true)
        byCandy++
      }
    }
    expect(byStage1).toBeGreaterThan(0)
    expect(byCandy).toBeGreaterThan(0)
  })
})

describe('the question', () => {
  it('has one to three right answers, and its own deck is one', () => {
    for (const q of four) {
      expect(q.answers.map((a) => a.archetype)).toEqual([q.archetype])
      expect(q.answers[0].odds).toBeGreaterThan(0.9)
    }
  })

  it('is never about a deck the cards make unlikely', () => {
    // The same list under two names, 1,000 plays to 60: the second is at 5.7%, never right.
    const cards = { ...SHARED, 'Ultra Ball': 4 }
    const questions = writeQuestions(
      [on('2026-12-20', ...times(1000, list('Known', cards)), ...times(60, list('Twin', cards)))],
      db,
      { seed: 1, count: 100 },
    )
    expect(questions).toHaveLength(100)
    expect(new Set(questions.map((q) => q.archetype))).toEqual(new Set(['Known']))
  })

  it('says why: every right answer with its odds, and the card that says the most', () => {
    const q = four.find((q) => q.archetype === 'Deck 0' && q.cards.length > 3)!
    // 4 / (4 + 3 × 0.0498) = 96%, or more when the Item is shown twice.
    expect(q.why).toMatch(/^Deck 0 9\d%\./)
    expect(q.why).toContain('Ultra Ball says the most: 100% of Deck 0 lists play it, against 0% of')
  })

  it('is never about "Other" or a deck with no name, nor offers them', () => {
    const other = { ...SHARED, 'Ultra Ball': 4 }
    const questions = writeQuestions(
      [
        on(
          '2026-12-20',
          ...times(300, list('Other', other)),
          ...times(300, list(null, other)),
          ...times(60, list('Named', other)),
        ),
      ],
      db,
      { seed: 1, count: 20 },
    )
    expect(questions).toHaveLength(20)
    for (const q of questions) expect(q.odds.map((o) => o.archetype)).toEqual(['Named'])
  })
})

describe('which decks come up', () => {
  it('follows how often each was played in the last two weeks', () => {
    // Half and half over the whole time, but 3 to 1 lately.
    const a = list('Rising', { ...SHARED, 'Ultra Ball': 4 })
    const b = list('Fading', { ...SHARED, 'Energy Switch': 4 })
    const questions = writeQuestions(
      [on('2026-11-20', ...times(120, b)), on('2026-12-20', ...times(180, a), ...times(60, b))],
      db,
      { seed: 1, count: 200 },
    )
    const rising = questions.filter((q) => q.archetype === 'Rising').length
    expect(rising / questions.length).toBeGreaterThan(0.65)
    expect(rising / questions.length).toBeLessThan(0.85)
  })

  it('leaves out decks with under 60 entries, and lists played under 5 times', () => {
    const lists = [
      ...times(60, list('Enough', { ...SHARED, 'Ultra Ball': 4 })),
      ...times(4, list('Enough', { ...SHARED, 'Poké Pad': 4 })),
      ...times(59, list('Few', { ...SHARED, 'Energy Switch': 4 })),
    ]
    const questions = writeQuestions([on('2026-12-20', ...lists)], db, { seed: 1, count: 50 })
    expect(questions).toHaveLength(50)
    for (const q of questions) {
      expect(q.archetype).toBe('Enough')
      expect(names(q)).not.toContain('Poké Pad')
    }
  })
})

describe('the seed', () => {
  it('gives the same questions again, and another seed gives others', () => {
    expect(writeQuestions(FOUR, db, { seed: 1, count: 100 })).toEqual(four)
    expect(writeQuestions(FOUR, db, { seed: 2, count: 100 })).not.toEqual(four)
  })

  it('gives the same questions whatever order the tournaments are read in', () => {
    const more = [
      ...FOUR,
      on('2026-12-13', ...times(60, list('Deck 0', { ...SHARED, "Lillie's Determination": 4 }))),
    ]
    const write = (ts: SavedTournament[]) => writeQuestions(ts, db, { seed: 1, count: 20 })
    expect(write(more.toReversed())).toEqual(write(more))
  })

  it('never writes one question twice, and stops when there are no more', () => {
    const only = { Dreepy: 1, 'Ultra Ball': 1, Switch: 1 }
    const questions = writeQuestions([on('2026-12-20', ...times(60, list('Tiny', only)))], db, {
      seed: 1,
      count: 50,
    })
    expect(questions).toHaveLength(1)
  })
})
