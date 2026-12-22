// @vitest-environment node
// Made-up lists of real cards + a seed → drill questions. The rules come from
// docs/decklist-drilling.md ("Which cards are shown", "Which answers are right"); what each made-up
// field of decks can be asked is worked out by hand beside it.

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { SavedList, SavedTournament } from '../decklists/standings.ts'
import { type Difficulty, questionWriter, seeded, writeQuestions } from './questions.ts'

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

/** `count` questions of each difficulty, or as many as there are. */
const write = (tournaments: SavedTournament[], options: { seed: number; count: number }) =>
  writeQuestions(tournaments, db, options).questions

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
// No Pokémon or Energy tells them apart, so none are easy: 50 medium and 50 hard.
const four = write(FOUR, { seed: 1, count: 50 })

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
    const questions = write(
      [
        on(
          '2026-12-20',
          ...times(60, list('Stage 1', { ...line, Drakloak: 4 })),
          ...times(60, list('Candy', { ...line, Duskull: 1 })),
        ),
      ],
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
    const questions = write(
      [on('2026-12-20', ...times(1000, list('Known', cards)), ...times(60, list('Twin', cards)))],
      { seed: 1, count: 50 },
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
    const questions = write(
      [
        on(
          '2026-12-20',
          ...times(300, list('Other', other)),
          ...times(300, list(null, other)),
          ...times(60, list('Named', other)),
        ),
      ],
      { seed: 1, count: 10 },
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
    const questions = write(
      [on('2026-11-20', ...times(120, b)), on('2026-12-20', ...times(180, a), ...times(60, b))],
      { seed: 1, count: 100 },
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
    const questions = write([on('2026-12-20', ...lists)], { seed: 1, count: 25 })
    expect(questions).toHaveLength(50)
    for (const q of questions) {
      expect(q.archetype).toBe('Enough')
      expect(names(q)).not.toContain('Poké Pad')
    }
  })
})

describe('the seed', () => {
  it('gives the same questions again, and another seed gives others', () => {
    expect(write(FOUR, { seed: 1, count: 50 })).toEqual(four)
    expect(write(FOUR, { seed: 2, count: 50 })).not.toEqual(four)
  })

  it('gives the same questions whatever order the tournaments are read in', () => {
    const more = [
      ...FOUR,
      on('2026-12-13', ...times(60, list('Deck 0', { ...SHARED, "Lillie's Determination": 4 }))),
    ]
    const read = (ts: SavedTournament[]) => write(ts, { seed: 1, count: 20 })
    expect(read(more.toReversed())).toEqual(read(more))
  })

  it('never writes one question twice, and stops when there are no more', () => {
    const only = { Dreepy: 1, 'Ultra Ball': 1, Switch: 1 }
    const questions = write([on('2026-12-20', ...times(60, list('Tiny', only)))], {
      seed: 1,
      count: 50,
    })
    // The same three cards, as a medium question and as a hard one.
    expect(questions.map((q) => q.difficulty)).toEqual(['medium', 'hard'])
  })
})

// Seven decks, each played 60 times. The three Dragapult decks share all but one line, so from
// Dragapult's own cards each is at a third: three right answers. Of the rest, by the copies they
// share with a Dragapult deck: Alakazam 27 (Trainers, Psychic, Fezandipiti ex), Mega Lucario 20
// (Trainers and Fezandipiti ex), Crustle 16 (Trainers), Rocket's Honchkrow 4 (Switch).
const TRAINERS = { "Boss's Orders": 4, 'Ultra Ball': 4, 'Poké Pad': 4, Switch: 4 }
const DRAGAPULT = {
  ...TRAINERS,
  Dreepy: 4,
  Drakloak: 4,
  'Dragapult ex': 3,
  'Fezandipiti ex': 4,
  'Fire Energy': 7,
  'Psychic Energy': 7,
}
const DECKS: Record<string, Record<string, number>> = {
  Dragapult: DRAGAPULT,
  'Dragapult Dusknoir': { ...DRAGAPULT, Duskull: 4, Dusclops: 4, Dusknoir: 2 },
  'Dragapult Blaziken': { ...DRAGAPULT, Torchic: 4, Combusken: 2, 'Blaziken ex': 3 },
  Alakazam: {
    ...TRAINERS,
    Abra: 4,
    Kadabra: 4,
    Alakazam: 4,
    'Fezandipiti ex': 4,
    'Psychic Energy': 7,
    'Buddy-Buddy Poffin': 4,
  },
  'Mega Lucario': {
    ...TRAINERS,
    Riolu: 4,
    'Mega Lucario ex': 4,
    'Fezandipiti ex': 4,
    'Fighting Energy': 9,
    'Night Stretcher': 4,
  },
  Crustle: { ...TRAINERS, Dwebble: 4, Crustle: 4, 'Grass Energy': 9, 'Rare Candy': 4 },
  "Rocket's Honchkrow": {
    Switch: 4,
    "Team Rocket's Murkrow": 4,
    "Team Rocket's Honchkrow": 4,
    "Team Rocket's Porygon": 4,
    'Energy Switch': 4,
    'Darkness Energy': 9,
  },
}
const FIELD = [
  on(
    '2026-12-20',
    ...Object.entries(DECKS).flatMap(([name, cards]) => times(60, list(name, cards))),
  ),
]
const field = questionWriter(FIELD, db)
/** What 40 seeds make of one deck's list. */
const ask = (name: string, difficulty: Difficulty, cards = DECKS[name], writer = field) =>
  Array.from({ length: 40 }, (_, seed) => writer.ask(list(name, cards), difficulty, seeded(seed)))
/** The same, for a list that can always be asked about. */
const asked = (...args: Parameters<typeof ask>) => ask(...args).map((q) => q!)
const cardOf = (name: string) => db.cardsByName(name)[0]
const energy = (q: { cards: { name: string }[] }) => names(q).filter((n) => n.endsWith(' Energy'))

describe('an easy question', () => {
  it('shows Pokémon, one named in the archetype, with every basic Energy type of the deck', () => {
    for (const q of asked('Dragapult', 'easy')) {
      expect(q.difficulty).toBe('easy')
      expect(names(q)).toContain('Dragapult ex')
      expect(energy(q).sort()).toEqual(['Basic Fire Energy', 'Basic Psychic Energy'])
      for (const n of names(q)) expect(cardOf(n).kind).not.toBe('trainer')
    }
    // "Rocket's" and "Mega" don't make a Pokémon the archetype's: its own name does.
    for (const q of asked("Rocket's Honchkrow", 'easy'))
      expect(names(q)).toContain("Team Rocket's Honchkrow")
    for (const q of asked('Mega Lucario', 'easy')) expect(names(q)).toContain('Mega Lucario ex')
  })

  it('shows the named Pokémon with all it evolves from', () => {
    for (const q of asked('Alakazam', 'easy'))
      expect(names(q)).toEqual(expect.arrayContaining(['Abra', 'Kadabra', 'Alakazam']))
  })

  it('needs no named Pokémon where the archetype names none', () => {
    const writer = questionWriter(
      [
        ...FIELD,
        on(
          '2026-12-20',
          ...times(60, list('Festival Lead', { ...TRAINERS, Goldeen: 4, Seaking: 4, Rellor: 4 })),
        ),
      ],
      db,
    )
    const cards = { ...TRAINERS, Goldeen: 4, Seaking: 4, Rellor: 4 }
    for (const q of asked('Festival Lead', 'easy', cards, writer)) expect(q.cards).toHaveLength(3)
  })

  it('offers four choices with one right answer, the others the likest that are not right', () => {
    let three = 0
    for (const q of asked('Dragapult', 'easy')) {
      const right = q.answers.map((a) => a.archetype)
      expect(right.toSorted()).toEqual(['Dragapult', 'Dragapult Blaziken', 'Dragapult Dusknoir'])
      expect(q.choices).toEqual(['Alakazam', 'Crustle', 'Dragapult', 'Mega Lucario'])
      three++
    }
    expect(three).toBe(40)
    for (const q of asked('Dragapult Dusknoir', 'easy')) {
      if (q.answers.length > 1) continue
      expect(q.choices).toEqual([
        'Alakazam',
        'Dragapult',
        'Dragapult Blaziken',
        'Dragapult Dusknoir',
      ])
    }
  })

  it('shows two more cards than it needs', () => {
    // Riolu, Mega Lucario ex and Fighting Energy settle it at 3. One card is left to add.
    for (const q of asked('Mega Lucario', 'easy')) expect(q.cards).toHaveLength(4)
    // Settled at 3 too, by Dwebble, Crustle and Grass Energy, with more than two left to add.
    const cards = { ...DECKS.Crustle, 'Fezandipiti ex': 1, Budew: 1, Munkidori: 1, Shaymin: 1 }
    for (const q of asked('Crustle', 'easy', cards)) expect(q.cards).toHaveLength(5)
  })

  it('shows at most 10 cards', () => {
    const energies = ['Fire', 'Water', 'Grass', 'Lightning', 'Fighting', 'Metal', 'Darkness']
    const cards = {
      ...DECKS.Dragapult,
      ...Object.fromEntries(energies.map((e) => [`${e} Energy`, 1])),
      Budew: 1,
      Munkidori: 1,
    }
    const questions = ask('Dragapult', 'easy', cards)
    // Eight types and Dragapult's line are 11 cards.
    expect(questions.every((q) => q === undefined)).toBe(true)
    const seven: Record<string, number> = { ...cards }
    delete seven['Metal Energy']
    for (const q of ask('Dragapult', 'easy', seven)) if (q) expect(q.cards).toHaveLength(10)
  })

  it('is not made where the list cannot show the named Pokémon, or three wrong choices', () => {
    const { Drakloak: _, ...candy } = { ...DRAGAPULT, 'Rare Candy': 4 }
    expect(ask('Dragapult', 'easy', candy).every((q) => q === undefined)).toBe(true)
    const small = questionWriter(
      [
        on(
          '2026-12-20',
          ...['Alakazam', 'Crustle', 'Mega Lucario'].flatMap((n) => times(60, list(n, DECKS[n]))),
        ),
      ],
      db,
    )
    expect(ask('Crustle', 'easy', DECKS.Crustle, small).every((q) => q === undefined)).toBe(true)
  })
})

describe('a medium question', () => {
  it('shows Pokémon and Trainers, none named in the archetype, and offers no choices', () => {
    for (const q of asked('Alakazam', 'medium')) {
      expect(q.difficulty).toBe('medium')
      expect(q.choices).toBeUndefined()
      expect(names(q)).not.toContain('Alakazam')
      const kinds = names(q).map((n) => cardOf(n).kind)
      expect(new Set(kinds)).toEqual(new Set(['pokemon', 'trainer']))
    }
  })

  it('is not made of a list whose Basics are all named', () => {
    const cards = { ...TRAINERS, 'Teal Mask Ogerpon ex': 4, 'Night Stretcher': 4 }
    const writer = questionWriter(
      [...FIELD, on('2026-12-20', ...times(60, list('Ogerpon', cards)))],
      db,
    )
    expect(ask('Ogerpon', 'medium', cards, writer).every((q) => q === undefined)).toBe(true)
  })
})

describe('a hard question', () => {
  it('shows Trainers and one Basic that many archetypes play', () => {
    // Fezandipiti ex is in five of the seven, Abra only in Alakazam.
    for (const q of asked('Alakazam', 'hard')) {
      expect(q.difficulty).toBe('hard')
      expect(q.choices).toBeUndefined()
      expect(names(q)[0]).toBe('Fezandipiti ex')
      for (const n of names(q).slice(1)) expect(cardOf(n).kind).toBe('trainer')
    }
  })

  it('is not made of a list with no such Basic', () => {
    expect(ask("Rocket's Honchkrow", 'hard').every((q) => q === undefined)).toBe(true)
  })
})

describe('what each archetype gave', () => {
  it('counts the questions of each difficulty, none included', () => {
    const { questions, gave } = writeQuestions(FIELD, db, { seed: 1, count: 30 })
    expect(gave.map((g) => g.archetype).toSorted()).toEqual(Object.keys(DECKS).toSorted())
    for (const g of gave)
      for (const d of ['easy', 'medium', 'hard'] as const)
        expect(g[d].made).toBe(
          questions.filter((q) => q.archetype === g.archetype && q.difficulty === d).length,
        )
    const honchkrow = gave.find((g) => g.archetype === "Rocket's Honchkrow")!
    expect(honchkrow.easy.made).toBeGreaterThan(0)
    expect(honchkrow.hard.made).toBe(0)
    expect(honchkrow.hard.tried).toBeGreaterThan(0)
  })
})
