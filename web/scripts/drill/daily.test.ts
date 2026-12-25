// @vitest-environment node
// Made-up lists of real cards → dailies (docs/decklist-drilling.md, "The daily"). 24 decks are each
// played less than the one before, so their places are known.

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { Drill } from '../../src/drill/question.ts'
import type { SavedList, SavedTournament } from '../decklists/standings.ts'
import { dailyWriter } from './daily.ts'
import { IMPORTANT } from './important.ts'

const db = new CardDb(
  JSON.parse(
    readFileSync(new URL('../../public/data/cards.json', import.meta.url), 'utf8'),
  ) as CardData,
)

/** What the decks share and are told apart by: each has one item of its own, and the rest with its neighbours,
 *  so some take two cards to tell. No kinds, so a name is one card. */
const items = db.cards.filter((c) => c.kind === 'trainer' && c.trainer === 'Item' && !c.aceSpec)
const basics = db.cards.filter(
  (c) => c.kind === 'pokemon' && c.stage === 'Basic' && db.cardsByName(c.name).length === 1,
)
const DECKS = 24
const nameOf = (i: number) => `Deck ${String.fromCharCode(65 + i)}`
/** Of a deck's 12 lists, a quarter add Air Balloon, a tech. */
const cardsOf = (i: number, n: number): Record<string, number> => ({
  ...Object.fromEntries([0, 1, 2].map((k) => [basics[(i + k) % DECKS].name, 2 + (k % 2)])),
  ...Object.fromEntries(
    [0, 1, 2, 3].map((k) => [items[DECKS + ((i + k) % DECKS)].name, 1 + ((i + k) % 4)]),
  ),
  [items[i].name]: 2,
  "Boss's Orders": 2,
  'Night Stretcher': 2,
  Switch: 1,
  ...(n % 4 === 0 && { 'Air Balloon': 1 }),
  'Basic Fire Energy': 7,
  // Tells the lists apart.
  'Basic Water Energy': 1 + n,
})
const list = (i: number, n: number): SavedList => ({
  placing: 1,
  archetype: nameOf(i),
  cards: Object.entries(cardsOf(i, n)).map(([name, count]) => ({
    name,
    print: db.cardsByName(name)[0].id,
    count,
  })),
})
/** Each list 5 times, and the first once more for every deck after this one: 84 entries of Deck A, 61 of Deck X. */
const lists = Array.from({ length: DECKS }, (_, i) =>
  Array.from({ length: 12 }, (_, n) =>
    Array.from({ length: n ? 5 : 5 + DECKS - i }, () => list(i, n)),
  ).flat(),
).flat()
const on = (date: string, of: SavedList[]): SavedTournament => ({
  form: 2,
  date: `${date}T18:00:00.000Z`,
  players: of.length,
  lists: of,
})
const writer = dailyWriter([on('2026-12-20', lists)], db)
const dailies = writer.writeDailies('2026-12-24', 14, 1)

const rank = (q: Drill) => writer.ranks.indexOf(q.archetype) + 1
const isDeck = (q: Drill) => q.type === 'archetype' || q.type === 'mulligan'
/** Every daily that fails, with what it asks. */
const failing = (ok: (questions: Drill[]) => boolean) =>
  dailies
    .filter((d) => !ok(d.questions))
    .map((d) => `${d.day}: ${d.questions.map((q) => `${q.type} ${q.difficulty} #${rank(q)}`)}`)

describe('the dailies', () => {
  it('rank the decks by how often they are played', () => {
    expect(writer.ranks).toEqual(Array.from({ length: DECKS }, (_, i) => nameOf(i)))
  })

  it('are one for each date in a row', () => {
    expect(dailies.map((d) => d.day).slice(0, 9)).toEqual([
      ...['2026-12-24', '2026-12-25', '2026-12-26', '2026-12-27', '2026-12-28'],
      ...['2026-12-29', '2026-12-30', '2026-12-31', '2027-01-01'],
    ])
    expect(dailies).toHaveLength(14)
  })

  it('ask a tech, an easy deck, two medium or hard decks, then two counts', () => {
    expect(
      failing(
        ([tech, easy, ...rest]) =>
          easy.type === 'archetype' &&
          easy.difficulty === 'easy' &&
          tech.type === 'tech' &&
          tech.difficulty === 'easy' &&
          rest.length === 4 &&
          rest.slice(0, 2).every((q) => isDeck(q) && q.difficulty !== 'easy') &&
          rest.slice(2).every((q) => q.difficulty === 'very hard'),
      ),
    ).toEqual([])
  })

  it('have six different decks', () => {
    expect(failing((qs) => new Set(qs.map((q) => q.archetype)).size === 6)).toEqual([])
  })

  it('have one of the 8 most played decks and one of the next 12 in each pair, in either order', () => {
    const isPair = (two: Drill[]) => {
      const [popular, less] = two.map(rank).sort((a, b) => a - b)
      return popular <= 8 && less > 8 && less <= 20
    }
    expect(failing((qs) => isPair(qs.slice(2, 4)) && isPair(qs.slice(4, 6)))).toEqual([])
    const first = new Set(dailies.map((d) => rank(d.questions[4]) <= 8))
    expect(first).toEqual(new Set([true, false]))
  })

  it('never have two mulligans, or two counts of one sort', () => {
    expect(
      failing(
        (qs) => qs.filter((q) => q.type === 'mulligan').length <= 1 && qs[4].type !== qs[5].type,
      ),
    ).toEqual([])
    expect(dailies.some((d) => d.questions.some((q) => q.type === 'mulligan'))).toBe(true)
  })

  it('put a medium deck before a hard one', () => {
    expect(
      failing((qs) => !(qs[2].difficulty === 'hard' && qs[3].difficulty === 'medium')),
    ).toEqual([])
  })

  it('ask no count or tech twice in two weeks', () => {
    const asked = dailies.flatMap((d) =>
      d.questions
        .filter((q) => !isDeck(q))
        .map((q) => [q.type, q.archetype, q.card, q.otherCard].join('|')),
    )
    expect(asked.filter((thing, i) => asked.indexOf(thing) !== i)).toEqual([])
  })

  it('ask how many only of cards that matter to the other player, Pokémon or Energy (owner, 2026-12-24)', () => {
    const counted = dailies.flatMap((d) => d.questions.slice(4).map((q) => q.card!))
    const cards = counted.flatMap((c) => db.cardsByName(c)[0] ?? [])
    const other = cards.filter(
      (c) =>
        !IMPORTANT.has(c.name) &&
        c.kind !== 'pokemon' &&
        !(c.kind === 'energy' && c.basic) &&
        !(c.kind === 'trainer' && c.trainer === 'Stadium'),
    )
    expect(other.map((c) => c.name)).toEqual([])
  })

  it('never show or offer one ACE SPEC beside another (owner, 2026-12-24)', () => {
    const isAce = (print: string) => !!db.cardOfPrint(print)?.aceSpec
    const questions = [
      ...dailies.flatMap((d) => d.questions),
      ...writer.writeSamples(1).flatMap((s) => s.questions),
    ]
    const wrong = questions.filter(({ card, question }) => {
      const choices = (question.choices ?? []).flatMap((c) =>
        typeof c === 'string' ? [] : [c.print],
      )
      const asked = db.cardsByName(card ?? '')[0]?.aceSpec ? 1 : 0
      const shown = question.cards.filter((c) => isAce(c.print)).length
      const offered = choices.filter(isAce).length
      return offered > 1 || (Math.max(asked, offered) > 0 && shown > 0)
    })
    expect(wrong.map((q) => `${q.archetype} ${q.card}`)).toEqual([])
  })

  it('know every card that matters by its name, and no ACE SPEC', () => {
    const wrong = [...IMPORTANT].filter((name) => db.cardsByName(name)[0]?.aceSpec !== undefined)
    expect(wrong).toEqual([])
    expect([...IMPORTANT].filter((name) => !db.cardsByName(name).length)).toEqual([])
  })

  it('leave those handed out as they are, and repeat nothing of them', () => {
    // The first three days are out, and new ones are written from the second on.
    const kept = new Map(dailies.slice(0, 3).map((d) => [d.day, d.lessons]))
    const again = writer.writeDailies('2026-12-25', 13, 7, kept)
    expect(again.map((d) => d.day)).toEqual(dailies.slice(3).map((d) => d.day))
    const lessons = [...dailies.slice(0, 3), ...again].flatMap((d) =>
      d.lessons.map((l) => l.lesson),
    )
    expect(lessons.filter((l, i) => lessons.indexOf(l) !== i)).toEqual([])
  })

  it('are the same for the same lists and seed', () => {
    expect(writer.writeDailies('2026-12-24', 14, 1)).toEqual(dailies)
    expect(writer.writeDailies('2026-12-24', 14, 2)).not.toEqual(dailies)
  })
})
