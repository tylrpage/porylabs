// @vitest-environment node
// Made-up lists of real cards + a seed → drill questions. The rules come from
// docs/decklist-drilling.md ("Which cards are shown", "Which answers are right"); what each made-up
// field of decks can be asked is worked out by hand beside it.

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { SavedList, SavedTournament } from '../decklists/standings.ts'
import { misfitText } from './misfits.ts'
import {
  ARCHETYPE_DIFFICULTIES,
  areVariants,
  hardnessOf,
  type ArchetypeDifficulty,
  questionWriter,
  seeded,
  SORTS,
  type CountQuestion,
  sortOf,
  writeQuestions,
} from './questions.ts'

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

/** `count` archetype questions of each difficulty, or as many as there are. The made-up decks have few clues,
 *  so one may settle several. */
const write = (tournaments: SavedTournament[], options: { seed: number; count: number }) =>
  writeQuestions(tournaments, db, {
    ...options,
    repeats: true,
    sorts: ARCHETYPE_DIFFICULTIES,
  }).questions.filter((q) => q.type === 'archetype')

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
const four = write(FOUR, { seed: 1, count: 50 })

describe('the cards shown', () => {
  it('are each there once: a second copy decides nothing (owner, 2026-12-24)', () => {
    const repeated = four.filter((q) => q.cards.some((c) => c.count !== 1))
    expect(repeated.map((q) => q.cards.map((c) => `${c.count} ${c.name}`))).toEqual([])
    expect(four.length).toBeGreaterThan(0)
  })
})

/** Medium and hard ones: easy ones add cards beyond what they need. */
const plain = four.filter((q) => q.difficulty !== 'easy')

const names = (q: { cards: { name: string }[] }) => q.cards.map((c) => c.name)

describe('the cards shown', () => {
  it('are 3 to 10, with a Basic Pokémon', () => {
    // Easy and medium: one card tells each deck, and none is played less, so none is hard.
    expect(four).toHaveLength(100)
    for (const q of four) {
      expect(q.cards.length).toBeGreaterThanOrEqual(3)
      expect(q.cards.length).toBeLessThanOrEqual(10)
      expect(new Set(names(q)).size).toBe(q.cards.length)
      expect(names(q).some((n) => ['Dreepy', 'Duskull', 'Fezandipiti ex'].includes(n))).toBe(true)
    }
  })

  it('stop at the first count where the question can be asked', () => {
    for (const q of plain) {
      const own = names(q).findIndex((n) => OWN.includes(n))
      expect(own).toBeGreaterThanOrEqual(0)
      if (q.cards.length > 3) expect(own).toBe(q.cards.length - 1)
    }
    expect(plain.some((q) => q.cards.length > 3)).toBe(true)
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

  it('takes no answer from how popular a deck is: only the cards shown tell decks apart', () => {
    // The same list under two names, 1,000 plays to 60: nothing shown tells them apart.
    const cards = { ...SHARED, 'Ultra Ball': 4 }
    const questions = write(
      [
        on(
          '2026-12-20',
          ...times(1000, list('Known', cards)),
          ...times(60, list('Known Twin', cards)),
        ),
      ],
      { seed: 1, count: 50 },
    )
    // Medium ones: only those can have two right answers.
    expect(questions).toHaveLength(50)
    for (const q of questions)
      expect(q.answers.map((a) => [a.archetype, a.odds.toFixed(2)])).toEqual([
        ['Known', '0.50'],
        ['Known Twin', '0.50'],
      ])
  })

  it('counts a deck with under 60 entries for that much less', () => {
    // 6 entries are a tenth of 60: 0.1 / 1.1 = 9% from the same cards.
    const cards = { ...SHARED, 'Ultra Ball': 4 }
    const questions = write(
      [on('2026-12-20', ...times(1000, list('Known', cards)), ...times(6, list('Rare', cards)))],
      { seed: 1, count: 10 },
    )
    expect(questions.length).toBeGreaterThan(0)
    for (const q of questions) expect(q.answers.map((a) => a.archetype)).toEqual(['Known'])
  })

  it('says why in a sentence: the card shown that rules out the others (owner)', () => {
    const q = four.find((q) => q.archetype === 'Deck 0' && q.cards.length > 3)!
    expect(q.why).toBe(
      `${q.choices ? 'Of these choices, ' : ''}Deck 0 is the only deck that plays Ultra Ball (100% of its lists).`,
    )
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
    expect(questions).toHaveLength(10)
    for (const q of questions) expect(q.odds.map((o) => o.archetype)).toEqual(['Named'])
  })
})

describe('which decks come up', () => {
  // About 15 seconds alone, near the usual limit.
  it('follows how often each was played in the last two weeks', () => {
    // Half and half over the whole time, but 3 to 1 lately.
    const a = list('Rising', { ...SHARED, 'Ultra Ball': 4 })
    const b = list('Fading', { ...SHARED, 'Energy Switch': 4 })
    const { gave } = writeQuestions(
      [on('2026-11-20', ...times(120, b)), on('2026-12-20', ...times(180, a), ...times(60, b))],
      db,
      { seed: 1, count: 100, repeats: true },
    )
    // The picks, not the questions: those are all different, and the one picked more runs out of them sooner.
    const picks = (archetype: string) =>
      SORTS.reduce((n, sort) => n + gave.find((g) => g.archetype === archetype)![sort].tried, 0)
    const share = picks('Rising') / (picks('Rising') + picks('Fading'))
    expect(share).toBeGreaterThan(0.72)
    expect(share).toBeLessThan(0.78)
  }, 60_000)

  it('leaves out decks with under 60 entries, and lists played under 5 times', () => {
    const lists = [
      ...times(60, list('Enough', { ...SHARED, 'Ultra Ball': 4 })),
      ...times(4, list('Enough', { ...SHARED, 'Poké Pad': 4 })),
      ...times(59, list('Few', { ...SHARED, 'Energy Switch': 4 })),
    ]
    const questions = write([on('2026-12-20', ...lists)], { seed: 1, count: 25 })
    expect(questions).toHaveLength(25)
    for (const q of questions) {
      expect(q.archetype).toBe('Enough')
      expect(names(q)).not.toContain('Poké Pad')
    }
  })
})

describe('the seed', () => {
  it('gives the same questions again, and another seed gives others', () => {
    const first = write(FOUR, { seed: 1, count: 15 })
    expect(first).toHaveLength(30)
    expect(write(FOUR, { seed: 1, count: 15 })).toEqual(first)
    expect(write(FOUR, { seed: 2, count: 15 })).not.toEqual(first)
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
    expect(questions.map((q) => q.difficulty)).toEqual(['medium'])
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
const ask = (name: string, difficulty: ArchetypeDifficulty, cards = DECKS[name], writer = field) =>
  Array.from({ length: 40 }, (_, seed) =>
    writer.askArchetype(list(name, cards), difficulty, seeded(seed)),
  )
const cardOf = (name: string) => db.cardsByName(name)[0]
const energy = (q: { cards: { name: string }[] }) => names(q).filter((n) => n.endsWith(' Energy'))

// Nine decks, each played 60 times, that show enough besides the Pokémon in their names.
const OTHERS = { Budew: 2, Munkidori: 2, 'Fezandipiti ex': 1 }
const LINES: Record<string, Record<string, number>> = {
  'Mega Lucario': {
    ...TRAINERS,
    Riolu: 4,
    'Mega Lucario ex': 3,
    Lunatone: 2,
    Dunsparce: 4,
    'Fighting Energy': 9,
  },
  'Lucario Hariyama': {
    ...TRAINERS,
    Riolu: 4,
    'Mega Lucario ex': 3,
    Lunatone: 2,
    Makuhita: 3,
    Hariyama: 3,
    'Meowth ex': 4,
    'Fighting Energy': 9,
  },
  Toucannon: {
    ...TRAINERS,
    Pikipek: 4,
    Trumbeak: 4,
    Toucannon: 4,
    'Fan Rotom': 2,
    Shaymin: 1,
    Genesect: 1,
  },
  Greninja: {
    ...TRAINERS,
    ...OTHERS,
    Froakie: 4,
    Frogadier: 4,
    'Greninja ex': 3,
    'Water Energy': 8,
  },
  'Mega Greninja': {
    ...TRAINERS,
    Froakie: 4,
    Frogadier: 4,
    'Mega Greninja ex': 3,
    'Latias ex': 2,
    'Water Energy': 8,
  },
  Dragapult: { ...DRAGAPULT, Budew: 4, Munkidori: 4 },
  'Dragapult Dusknoir': { ...DRAGAPULT, Duskull: 4, Dusclops: 4, Dusknoir: 2, Shaymin: 2 },
  'Dragapult Blaziken': {
    ...DRAGAPULT,
    Torchic: 4,
    Combusken: 2,
    'Blaziken ex': 3,
    'Meowth ex': 4,
  },
  'Alakazam Dusknoir': {
    ...TRAINERS,
    Abra: 4,
    Kadabra: 4,
    Alakazam: 4,
    Duskull: 4,
    Dusclops: 4,
    Dusknoir: 2,
    Genesect: 2,
    'Psychic Energy': 7,
  },
}
const lines = questionWriter(
  [
    on(
      '2026-12-20',
      ...Object.entries(LINES).flatMap(([name, cards]) => times(60, list(name, cards))),
    ),
  ],
  db,
)
/** The questions 40 seeds make of the deck's list: at least one. */
const madeOf = (name: string, difficulty: ArchetypeDifficulty) => {
  const made = ask(name, difficulty, LINES[name], lines).filter((q) => q !== undefined)
  expect(made.length).toBeGreaterThan(0)
  return made
}

// Owner, 2026-12-22: easy and medium questions never show a Pokémon of the deck's name or icons, or what it
// evolves from.
describe('an easy question', () => {
  it('shows Pokémon and Trainers, with every basic Energy type of the deck', () => {
    for (const q of madeOf('Dragapult', 'easy')) {
      expect(q.difficulty).toBe('easy')
      expect(energy(q).sort()).toEqual(['Basic Fire Energy', 'Basic Psychic Energy'])
    }
  })

  it("never shows a Pokémon of the deck's name, or what evolves into it", () => {
    const hidden = {
      Toucannon: ['Pikipek', 'Trumbeak', 'Toucannon'],
      'Mega Lucario': ['Riolu', 'Mega Lucario ex'],
      'Mega Greninja': ['Froakie', 'Frogadier', 'Mega Greninja ex'],
      'Dragapult Blaziken': ['Dreepy', 'Drakloak', 'Dragapult ex', 'Torchic', 'Blaziken ex'],
    }
    for (const [deck, cards] of Object.entries(hidden))
      for (const q of madeOf(deck, 'easy')) for (const n of cards) expect(names(q)).not.toContain(n)
  })

  it('never shows a Pokémon of its icons either', () => {
    // Limitless's icons for Dhelmise are Dhelmise and Banette, which Shuppet evolves into.
    const cards = { ...TRAINERS, Dhelmise: 4, Shuppet: 2, Poltchageist: 2, Genesect: 1, Gwynn: 4 }
    const tournaments = [...FIELD, on('2026-12-20', ...times(60, list('Dhelmise', cards)))]
    const shows = (icons: Record<string, string[]>) =>
      ask('Dhelmise', 'easy', cards, questionWriter(tournaments, db, icons)).flatMap((q) =>
        q ? names(q) : [],
      )
    expect(shows({})).toContain('Shuppet')
    const pictured = shows({ Dhelmise: ['dhelmise', 'banette'] })
    expect(pictured).toContain('Poltchageist')
    expect(pictured).not.toContain('Shuppet')
    expect(shows({ Dhelmise: ['genesect-mega'] })).not.toContain('Genesect')
  })

  it('is asked only when the cards settle on one deck, and says which card does', () => {
    // As the Dragapult decks of December 2026: one is five times as popular, and Crushing Hammer is what
    // it alone plays of these.
    const base = { ...DRAGAPULT, Budew: 4 }
    const decks: Record<string, Record<string, number>> = {
      Dragapult: { ...base, 'Crushing Hammer': 4 },
      'Dragapult Dudunsparce': { ...base, Dawn: 4 },
      'Dragapult Dusknoir': { ...base, Hilda: 4 },
      'Dragapult Blaziken': { ...base, Crispin: 4 },
    }
    const writer = questionWriter(
      [
        on(
          '2026-12-20',
          ...Object.entries(decks).flatMap(([name, cards]) =>
            times(name === 'Dragapult' ? 300 : 60, list(name, cards)),
          ),
        ),
      ],
      db,
    )
    const questions = ask('Dragapult', 'easy', decks.Dragapult, writer).filter((q) => !!q)
    expect(questions.length).toBeGreaterThan(0)
    for (const q of questions) {
      expect(q.answers.map((a) => a.archetype)).toEqual(['Dragapult'])
      expect(names(q)).toContain('Crushing Hammer')
      expect(q.choices).toEqual(Object.keys(decks).sort())
      expect(q.why).toBe(
        'Of these choices, Dragapult is the only deck that plays Crushing Hammer (100% of its lists).',
      )
    }
  })

  it('offers four choices with one right answer, the others the likest', () => {
    // By the cards they share with it: the two other Dragapult decks, then Mega Greninja and the rest.
    for (const q of madeOf('Dragapult', 'easy')) {
      expect(q.choices).toHaveLength(4)
      expect(q.choices).toEqual(
        expect.arrayContaining(['Dragapult', 'Dragapult Blaziken', 'Dragapult Dusknoir']),
      )
    }
  })

  it('shows two more cards than it needs', () => {
    // Fan Rotom is in no other deck: with it among the first 3, the question is settled at 3.
    const settled = madeOf('Toucannon', 'easy').filter((q) =>
      names(q).slice(0, 3).includes('Fan Rotom'),
    )
    expect(settled.length).toBeGreaterThan(0)
    for (const q of settled) expect(q.cards).toHaveLength(5)
  })

  it('shows at most 10 cards', () => {
    const energies = ['Fire', 'Water', 'Grass', 'Lightning', 'Fighting', 'Metal', 'Darkness']
    const cards = {
      ...LINES.Dragapult,
      ...Object.fromEntries(energies.map((e) => [`${e} Energy`, 1])),
    }
    // Eight types, and at least a Basic and the Trainer or Pokémon that settles it, are 10 cards or more.
    for (const q of ask('Dragapult', 'easy', cards, lines)) if (q) expect(q.cards).toHaveLength(10)
  })

  it('is not made where no card tells the deck apart, or with too few choices', () => {
    // In FIELD the three Dragapult decks share all of Dragapult's cards.
    expect(ask('Dragapult', 'easy').every((q) => q === undefined)).toBe(true)
    const small = questionWriter(
      [
        on(
          '2026-12-20',
          ...['Toucannon', 'Dragapult', 'Mega Lucario'].flatMap((n) =>
            times(60, list(n, LINES[n])),
          ),
        ),
      ],
      db,
    )
    expect(ask('Toucannon', 'easy', LINES.Toucannon, small).every((q) => !q)).toBe(true)
  })
})

describe('a medium question', () => {
  it('shows Pokémon and Trainers, none named in the archetype, and offers no choices', () => {
    for (const q of madeOf('Mega Lucario', 'medium')) {
      expect(q.difficulty).toBe('medium')
      expect(q.choices).toBeUndefined()
      expect(names(q)).not.toContain('Mega Lucario ex')
      const kinds = names(q).map((n) => cardOf(n).kind)
      expect(new Set(kinds)).toEqual(new Set(['pokemon', 'trainer']))
    }
  })

  it("shows nothing that evolves into a Pokémon of the deck's name", () => {
    for (const q of madeOf('Mega Lucario', 'medium')) expect(names(q)).not.toContain('Riolu')
    for (const q of madeOf('Toucannon', 'medium'))
      for (const n of ['Pikipek', 'Trumbeak']) expect(names(q)).not.toContain(n)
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

describe('several right answers (owner, 2026-12-22)', () => {
  const cards = { ...TRAINERS, Lunatone: 3, 'Meowth ex': 2, 'Premium Power Pro': 4 }
  const twins = (a: string, b: string) =>
    questionWriter(
      [...FIELD, on('2026-12-20', ...times(60, list(a, cards)), ...times(60, list(b, cards)))],
      db,
    )
  const made = (
    writer: ReturnType<typeof twins>,
    archetype: string,
    difficulty: ArchetypeDifficulty,
  ) => ask(archetype, difficulty, cards, writer).filter((q) => q !== undefined)

  it('are for typed questions, about variants of one deck', () => {
    const writer = twins('Mega Lucario', 'Lucario Hariyama')
    const medium = made(writer, 'Mega Lucario', 'medium')
    expect(medium.length).toBeGreaterThan(0)
    for (const q of medium)
      expect(q.answers.map((a) => a.archetype)).toEqual(['Lucario Hariyama', 'Mega Lucario'])
    expect(made(writer, 'Mega Lucario', 'easy')).toEqual([])
  })

  it('are never different decks', () => {
    const writer = twins('Mega Lucario', 'Basic Box')
    for (const difficulty of ['easy', 'medium', 'hard'] as const)
      expect(made(writer, 'Mega Lucario', difficulty)).toEqual([])
  })

  it.each([
    ['Dragapult', 'Dragapult Dudunsparce', true],
    ['Mega Lucario', 'Lucario Hariyama', true],
    ['Festival Lead', 'Seaking Festival Lead', true],
    ['Alakazam Dudunsparce', 'Lopunny Dudunsparce', false],
    ["N's Zoroark", "N's Zekrom", false],
    ['Basic Box', 'Raging Bolt Ogerpon', false],
  ])('%s and %s: variants %s', (a, b, are) => {
    expect(areVariants(a, b)).toBe(are)
    expect(areVariants(b, a)).toBe(are)
  })
})

describe('a sheet of questions', () => {
  it('asks about each card of a deck once in a sort (owner, 2026-12-22)', () => {
    const { questions } = writeQuestions(FOUR, db, { seed: 1, count: 20 })
    const asked = questions.flatMap((q) => (q.type === 'count' ? [`${q.archetype} ${q.card}`] : []))
    expect(asked.length).toBeGreaterThan(10)
    expect(new Set(asked).size).toBe(asked.length)
  })
})

describe('the clue of an archetype question', () => {
  it('settles one question of a sort only, so no card is the answer to several', () => {
    const easy = writeQuestions(
      [
        on(
          '2026-12-20',
          ...Object.entries(LINES).flatMap(([name, cards]) => times(60, list(name, cards))),
        ),
      ],
      db,
      { seed: 1, count: 20 },
    ).questions.filter((q) => q.type === 'archetype')
    expect(easy.length).toBeGreaterThan(10)
    const clues = easy.map((q) => `${q.difficulty} ${q.clue.toSorted().join()}`)
    expect(new Set(clues).size).toBe(clues.length)
  })

  it('never has a card that gives away another right answer', () => {
    // Two variants with the same cards: Makuhita gives away only the one with Hariyama in its name.
    const cards = { ...TRAINERS, Makuhita: 2, Lunatone: 3, 'Meowth ex': 2, 'Premium Power Pro': 4 }
    const writer = questionWriter(
      [
        ...FIELD,
        on(
          '2026-12-20',
          ...times(60, list('Mega Lucario', cards)),
          ...times(60, list('Lucario Hariyama', cards)),
        ),
      ],
      db,
    )
    const made = ask('Mega Lucario', 'medium', cards, writer).filter((q) => q !== undefined)
    expect(made.length).toBeGreaterThan(0)
    for (const q of made) {
      expect(q.answers).toHaveLength(2)
      expect(names(q)).not.toContain('Makuhita')
    }
  })
})

describe('a card that only another named variant plays (owner, 2026-12-24)', () => {
  // 20 different lists of each variant before the newest two weeks, and 20 in them, by their Energy.
  const variant = (name: string, cards: Record<string, number>, from: number) =>
    Array.from({ length: 20 }, (_, i) =>
      times(5, list(name, { ...TRAINERS, Riolu: 4, ...cards, 'Fighting Energy': from + i })),
    ).flat()
  const day = (date: string, from: number) =>
    on(
      date,
      ...variant('Mega Lucario', { Dunsparce: 4, 'Mega Lucario ex': 3 }, from),
      ...variant('Lucario Hariyama', { Makuhita: 3, Hariyama: 3, 'Mega Lucario ex': 3 }, from),
    )
  const { askables } = questionWriter([day('2026-11-20', 1), day('2026-12-20', 21)], db)

  it('is asked about with the card that says which it is, and only what both are called', () => {
    const found = askables().filter((a) => a.isAbsent && a.archetype === 'Lucario Hariyama')
    const about = found.find((a) => a.card === 'Dunsparce' && a.otherCard === 'Hariyama')!
    const question = about.ask(about.lists[0], seeded(1)) as CountQuestion
    expect(question.named).toBe('Lucario')
    expect(question.answers).toEqual([0])
    expect(question.cards.map((c) => c.name)).toContain('Hariyama')
    expect(question.why).toBe(
      'Lucario decks with Hariyama rarely play Dunsparce: 0% do. Without Hariyama, 100% play Dunsparce.',
    )
  })
})

describe("an owner's name that the deck's name has too", () => {
  it('is a hint for easy questions only (owner, 2026-12-22)', () => {
    const cards = {
      ...TRAINERS,
      "N's Zorua": 4,
      "N's Zoroark ex": 4,
      "N's Zekrom": 2,
      "N's PP Up": 4,
      'Fezandipiti ex': 1,
      Munkidori: 2,
      'Pecharunt ex': 2,
      'Night Stretcher': 3,
      'Binding Mochi': 4,
      'Darkness Energy': 7,
    }
    const writer = questionWriter(
      [...FIELD, on('2026-12-20', ...times(60, list("N's Zoroark", cards)))],
      db,
    )
    const shows = (difficulty: ArchetypeDifficulty) =>
      ask("N's Zoroark", difficulty, cards, writer).flatMap((q) => (q ? names(q) : []))
    expect(shows('easy')).toContain("N's PP Up")
    // Another's name is no hint: Boss's Orders.
    expect(shows('medium')).toContain("Boss's Orders")
    for (const difficulty of ['medium', 'hard'] as const)
      expect(shows(difficulty).filter((n) => n.startsWith("N's"))).toEqual([])
  })
})

describe('how hard a typed question is (owner, 2026-12-22)', () => {
  it('counts the cards beyond the clue twice, then the clue, its best card and how niche the deck is', () => {
    // One card that settles it alone, of the most played deck, with 9 more: nothing is hard about it.
    expect(hardnessOf(10, 1, 1, 0)).toBe(0)
    // Three cards that say nothing alone, and no other, of the least played deck.
    expect(hardnessOf(3, 3, 0, 1)).toBe(1)
    // (2 × (1 - 1/9) + 1/2 + 1/2 + 1) / 5
    expect(hardnessOf(3, 2, 0.5, 1)).toBeCloseTo(0.756, 3)
  })

  it('makes one deck medium with many more cards than the clue, and hard with few', () => {
    // Only Niche plays both Ultra Ball and Poké Pad, and it is played least. Alone each says half, so with n
    // cards it is (2 × (1 - (n - 2) / 9) + 2) / 5: 0.6 or more up to 6 cards, 0.5 or less from 9.
    const cards = { ...SHARED, 'Ultra Ball': 4, 'Poké Pad': 4 }
    const writer = questionWriter(
      [
        on(
          '2026-12-20',
          ...times(60, list('Niche', cards)),
          ...times(120, list('Left', { ...SHARED, 'Ultra Ball': 4 })),
          ...times(120, list('Right', { ...SHARED, 'Poké Pad': 4 })),
        ),
      ],
      db,
    )
    const made = (difficulty: ArchetypeDifficulty) =>
      ask('Niche', difficulty, cards, writer).filter((q) => q !== undefined)
    for (const [difficulty, least, most] of [
      ['medium', 9, 10],
      ['hard', 3, 6],
    ] as const) {
      const questions = made(difficulty)
      expect(questions.length).toBeGreaterThan(0)
      for (const q of questions) {
        expect(q.difficulty).toBe(difficulty)
        expect(q.choices).toBeUndefined()
        expect(q.clue.toSorted()).toEqual(['Poké Pad', 'Ultra Ball'])
        expect(q.cards.length).toBeGreaterThanOrEqual(least)
        expect(q.cards.length).toBeLessThanOrEqual(most)
      }
    }
  })
})

// Owner, 2026-12-23: from an opponent's mulligan, so no Basic Pokémon is shown.
describe('a mulligan question', () => {
  const isBasic = (name: string) => {
    const card = cardOf(name)
    return card.kind === 'pokemon' && card.stage === 'Basic'
  }
  const mulligans = (
    name: string,
    difficulty: ArchetypeDifficulty,
    cards = LINES[name],
    writer = lines,
  ) =>
    Array.from({ length: 40 }, (_, seed) =>
      writer.askArchetype(list(name, cards), difficulty, seeded(seed), 'mulligan'),
    ).filter((q) => q !== undefined)

  it('shows no Basic, at any difficulty, where every other question shows one', () => {
    // Night Stretcher alone tells Own, the most played. Only both Ultra Ball and Poké Pad tell Niche, the least.
    const decks: [number, string, string[]][] = [
      [180, 'Own', ['Night Stretcher']],
      [60, 'Niche', ['Ultra Ball', 'Poké Pad']],
      [120, 'Left', ['Ultra Ball']],
      [120, 'Right', ['Poké Pad']],
    ]
    const lists = decks.flatMap(([n, name, own]) =>
      times(n, list(name, { ...SHARED, ...Object.fromEntries(own.map((c) => [c, 4])) })),
    )
    const { questions } = writeQuestions([on('2026-12-20', ...lists)], db, {
      seed: 1,
      count: 20,
      repeats: true,
    })
    const [mulligan, others] = [true, false].map((is) =>
      questions.filter((q) => (q.type === 'mulligan') === is),
    )
    expect(new Set(mulligan.map((q) => q.difficulty))).toEqual(new Set(['easy', 'medium', 'hard']))
    for (const q of mulligan) {
      expect(sortOf(q)).toBe('mulligan')
      expect(names(q).filter(isBasic)).toEqual([])
      expect(q.cards.length).toBeGreaterThanOrEqual(3)
      expect(q.cards.length).toBeLessThanOrEqual(10)
    }
    expect(others.length).toBeGreaterThan(60)
    for (const q of others) expect(names(q).some(isBasic)).toBe(true)
  })

  it('shows an evolved Pokémon without what it evolves from, but none that gives the deck away', () => {
    // Kirlia is in the archetype's name. Dreepy, which Drakloak evolves from, is a Basic.
    const cards = { ...TRAINERS, Ralts: 4, Kirlia: 4, Dreepy: 4, Drakloak: 4, 'Night Stretcher': 3 }
    const writer = questionWriter(
      [...FIELD, on('2026-12-20', ...times(60, list('Kirlia Box', cards)))],
      db,
    )
    for (const difficulty of ['easy', 'medium'] as const) {
      const shown = mulligans('Kirlia Box', difficulty, cards, writer).flatMap(names)
      expect(shown).toContain('Drakloak')
      expect(shown).not.toContain('Kirlia')
      expect(shown).not.toContain('Dreepy')
    }
  })

  it('has four choices with one right answer when easy, with every basic Energy type', () => {
    const easy = mulligans(
      'Dragapult Blaziken',
      'easy',
      {
        ...LINES['Dragapult Blaziken'],
        Hilda: 4,
      },
      questionWriter(
        [
          on(
            '2026-12-20',
            ...Object.entries(LINES).flatMap(([name, cards]) =>
              times(60, list(name, name === 'Dragapult Blaziken' ? { ...cards, Hilda: 4 } : cards)),
            ),
          ),
        ],
        db,
      ),
    )
    expect(easy.length).toBeGreaterThan(0)
    for (const q of easy) {
      expect(q.choices).toHaveLength(4)
      expect(q.answers.map((a) => a.archetype)).toEqual(['Dragapult Blaziken'])
      expect(energy(q).sort()).toEqual(['Basic Fire Energy', 'Basic Psychic Energy'])
    }
  })

  // Three decks that differ only in their Energy: one type settles Single, and Pair is the only one with
  // both of its types, each of which another deck has too. All are played as much, so none is niche.
  const BOX = { ...TRAINERS, 'Night Stretcher': 4, 'Energy Switch': 4, Crispin: 4, Budew: 4 }
  const ENERGIES: Record<string, Record<string, number>> = {
    Single: { ...BOX, 'Grass Energy': 12 },
    Pair: { ...BOX, 'Fire Energy': 6, 'Psychic Energy': 6 },
    Fire: { ...BOX, 'Fire Energy': 6, 'Water Energy': 6 },
    Psychic: { ...BOX, 'Psychic Energy': 6, 'Water Energy': 6 },
  }
  const energies = questionWriter(
    [
      on(
        '2026-12-20',
        ...Object.entries(ENERGIES).flatMap(([name, cards]) => times(60, list(name, cards))),
      ),
    ],
    db,
  )

  it('can show Energy when typed, and a clue of two types is no harder than a clue of one', () => {
    const made = (name: string) => mulligans(name, 'medium', ENERGIES[name], energies)
    const [one, two] = [made('Single'), made('Pair')]
    expect(one.length).toBeGreaterThan(0)
    expect(two.length).toBeGreaterThan(0)
    for (const q of one) expect(q.clue).toEqual(['Basic Grass Energy'])
    for (const q of two)
      expect(q.clue.toSorted()).toEqual(['Basic Fire Energy', 'Basic Psychic Energy'])
    // By hand, from the cards beyond the clue alone: 2 × (1 - beyond / 9) / 5.
    for (const q of [...one, ...two])
      expect(q.hardness).toBeCloseTo((2 * (1 - (q.cards.length - q.clue.length) / 9)) / 5, 5)
  })

  it('keeps to the hardness limits, and shows no card with the owner of the deck when typed', () => {
    const cards = {
      ...DECKS["Rocket's Honchkrow"],
      "Team Rocket's Energy": 4,
      "Team Rocket's Petrel": 4,
      'Night Stretcher': 4,
      Crispin: 4,
      'Buddy-Buddy Poffin': 4,
      'Crushing Hammer': 4,
      Judge: 4,
      Dawn: 4,
    }
    const writer = questionWriter(
      [
        ...FIELD.map((t) => ({
          ...t,
          lists: t.lists.filter((l) => l.archetype !== "Rocket's Honchkrow"),
        })),
        on('2026-12-20', ...times(60, list("Rocket's Honchkrow", cards))),
      ],
      db,
    )
    const medium = mulligans("Rocket's Honchkrow", 'medium', cards, writer)
    expect(medium.length).toBeGreaterThan(0)
    for (const q of medium) {
      expect(q.hardness).toBeLessThanOrEqual(0.5)
      expect(names(q).filter((n) => n.startsWith('Team Rocket'))).toEqual([])
    }
    const shown = mulligans("Rocket's Honchkrow", 'easy', cards, writer).flatMap(names)
    expect(shown).toContain("Team Rocket's Petrel")
  })
})

// Made-up fields where every share is set by hand: so many of a deck's 100 lists play each of these
// beside what all of them play.
const sevenDecks = field
describe('why the deck picked is wrong (owner)', () => {
  const EVERY = { Budew: 4, Switch: 4, Judge: 4 }
  const both = { 'Crushing Hammer': 4, Dawn: 4 }
  const [hammer, dawn] = [{ 'Crushing Hammer': 4 }, { Dawn: 4 }]
  type Parts = [number, Record<string, number>][]
  const writerOf = (decks: Record<string, Parts>) =>
    questionWriter(
      [
        on(
          '2026-12-20',
          ...Object.entries(decks).flatMap(([name, parts]) =>
            parts.flatMap(([n, cards]) => times(n, list(name, { ...EVERY, ...cards }))),
          ),
        ),
      ],
      db,
    )
  /** What 40 seeds ask of a list of this deck with both cards, each with both shown. */
  const asked = (
    decks: Record<string, Parts>,
    name: string,
    difficulty: ArchetypeDifficulty = 'easy',
  ) =>
    ask(name, difficulty, { ...EVERY, ...both }, writerOf(decks))
      .filter((q) => q !== undefined)
      .filter((q) => names(q).includes('Crushing Hammer') && names(q).includes('Dawn'))
  /** Every line said of the deck, its cards in the order of the alphabet. */
  const linesOf = (questions: ReturnType<typeof asked>, picked: string) => {
    expect(questions.length).toBeGreaterThan(0)
    const said = questions.map((q) =>
      misfitText(picked, q.answers[0].archetype, names(q), q.misfits[picked]),
    )
    return [
      ...new Set(
        said.map((s) => s.replace('Dawn and Crushing Hammer', 'Crushing Hammer and Dawn')),
      ),
    ]
  }
  const field: Record<string, Parts> = {
    Known: [[100, both]],
    Never: [[100, dawn]],
    Apart: [
      [48, hammer],
      [48, dawn],
      [4, both],
    ],
    'Known Twin': [
      [95, hammer],
      [5, both],
    ],
  }

  it('names a card shown that the deck never plays, or much less than the right one', () => {
    const questions = asked(field, 'Known')
    expect(linesOf(questions, 'Never')).toEqual([
      'Not Never: none of its lists play Crushing Hammer (100% of Known lists do).',
    ])
    // A variant of the right deck gets the same line.
    expect(linesOf(questions, 'Known Twin')).toEqual([
      'Not Known Twin: 5% of its lists play Dawn (100% of Known lists do).',
    ])
  })

  it('names cards it plays but rarely together', () => {
    expect(linesOf(asked(field, 'Known'), 'Apart')).toEqual([
      'Not Apart: 4% of its lists play both Crushing Hammer and Dawn (100% of Known lists do).',
    ])
  })

  it('names two cards it plays less where one alone does not rule it out', () => {
    // 20% play each, and 4% both.
    const seldom: Parts = [
      [4, both],
      [16, hammer],
      [16, dawn],
      [64, {}],
    ]
    const [line, ...others] = linesOf(
      asked({ ...field, Seldom: seldom, Apart: [[100, {}]] }, 'Known'),
      'Seldom',
    )
    expect(line).toMatch(
      /^Not Seldom: 20% of its lists play (Crushing Hammer|Dawn) \(100% of Known lists do\), and 20% play (Crushing Hammer|Dawn) \(100%\)\.$/,
    )
    expect(others.length).toBeLessThan(2)
  })

  it('compares with the likeliest of several right answers', () => {
    // Asked from a Known Twin list, where 80% play Crushing Hammer: Known fits better.
    const twins: Record<string, Parts> = {
      Known: [[100, both]],
      'Known Twin': [
        [80, both],
        [20, dawn],
      ],
      Never: [[100, dawn]],
    }
    const questions = asked(twins, 'Known Twin', 'medium')
    for (const q of questions)
      expect(q.answers.map((a) => a.archetype)).toEqual(['Known', 'Known Twin'])
    expect(linesOf(questions, 'Never')).toEqual([
      'Not Never: none of its lists play Crushing Hammer (100% of Known lists do).',
    ])
  })

  it('has a line for every deck that can be picked and is not right', () => {
    const missing: string[] = []
    let checked = 0
    for (const [decks, writer] of [
      [DECKS, sevenDecks],
      [LINES, lines],
    ] as const)
      for (const name of Object.keys(decks))
        for (const type of ['archetype', 'mulligan'] as const)
          for (const difficulty of ARCHETYPE_DIFFICULTIES)
            for (let seed = 0; seed < 5; seed++) {
              const q = writer.askArchetype(list(name, decks[name]), difficulty, seeded(seed), type)
              if (!q) continue
              const right = q.answers.map((a) => a.archetype)
              for (const deck of q.choices ?? Object.keys(decks)) {
                checked++
                const cards = q.misfits[deck]?.[0].length ?? 0
                if (right.includes(deck) ? cards !== 0 : cards < 1 || cards > 3)
                  missing.push(`${type} ${difficulty} ${name} ${seed}: ${deck} has ${cards} cards`)
              }
            }
    expect(checked).toBeGreaterThan(500)
    expect(missing).toEqual([])
  })

  it('lets a deck be picked from 20 entries, and never has one with fewer among the right answers', () => {
    // The same list as Known, so from 20 entries, a third of 60, it holds a quarter of the odds.
    const withTwin = (entries: number): Record<string, Parts> => ({
      Known: [[100, both]],
      'Known Twin': [[entries, both]],
      Never: [[100, dawn]],
    })
    expect(writerOf(withTwin(20)).decks).toEqual(['Known', 'Known Twin', 'Never'])
    const two = asked(withTwin(20), 'Known', 'medium')
    expect(two.length).toBeGreaterThan(0)
    for (const q of two) expect(q.answers.map((a) => a.archetype)).toEqual(['Known', 'Known Twin'])

    // It still counts in the odds, so those cards leave an answer nobody could pick: not asked.
    expect(writerOf(withTwin(19)).decks).toEqual(['Known', 'Never'])
    expect(asked(withTwin(19), 'Known', 'medium')).toEqual([])
    // One too rare to be right is no name to pick, and stays in the odds.
    const few = asked(withTwin(6), 'Known', 'medium')
    expect(few.length).toBeGreaterThan(0)
    for (const q of few) {
      expect(Object.keys(q.misfits)).toEqual(['Never'])
      expect(q.odds.map((o) => o.archetype)).toContain('Known Twin')
    }
  })
})

describe('what each archetype gave', () => {
  it('counts the questions of each sort, none included', () => {
    const { questions, gave } = writeQuestions(FIELD, db, { seed: 1, count: 30 })
    expect(gave.map((g) => g.archetype).toSorted()).toEqual(Object.keys(DECKS).toSorted())
    for (const g of gave)
      for (const s of ['easy', 'medium', 'hard', 'mulligan', 'count', 'energy', 'fact'] as const)
        expect(g[s].made).toBe(
          questions.filter((q) => q.archetype === g.archetype && sortOf(q) === s).length,
        )
    const honchkrow = gave.find((g) => g.archetype === "Rocket's Honchkrow")!
    expect(honchkrow.easy.made).toBeGreaterThan(0)
    expect(honchkrow.hard.made).toBe(0)
    expect(honchkrow.hard.tried).toBeGreaterThan(0)
  })
})

// One archetype's lists, 100 entries. By hand, over all of them:
//   Alakazam 4 in all; Ultra Ball 3 in 90, 4 in 10; Boss's Orders 2 in 50, 3 in 50; Switch 1, 2 or
//   3 in a third each; Rare Candy 0 in 50, 1 in 50; Night Stretcher 0 in 90.
const COMMON = { Kadabra: 4, Dunsparce: 3, 'Buddy-Buddy Poffin': 4, 'Poké Pad': 4 }
const ABRA = { usual: 'MEG-54', teleporter: 'TWM-80' }
/** A list whose Abra are the usual kind but for some of the other. */
function alakazam(cards: Record<string, number>, others = 0, all = 4): SavedList {
  const made = list('Alakazam', { ...COMMON, ...cards })
  const abra = (print: string, count: number) => ({ name: 'Abra', print, count })
  const kinds = [abra(ABRA.usual, all - others), abra(ABRA.teleporter, others)]
  return { ...made, cards: [...made.cards, ...kinds.filter((c) => c.count > 0)] }
}
const PSYCHIC = { 'Psychic Energy': 7 }
/** 100 lists, each with what `cards` gives for its number. */
const hundred = (cards: (i: number) => Record<string, number>, others: (i: number) => number) => [
  on('2026-12-20', ...Array.from({ length: 100 }, (_, i) => alakazam(cards(i), others(i)))),
]
/** Every count question 60 seeds make of the list. */
const countsOf = (field: SavedTournament[], of: SavedList, type: 'count' | 'energy') => {
  const writer = questionWriter(field, db)
  const made = Array.from({ length: 60 }, (_, seed) => writer.askCount(of, type, seeded(seed)))
  return made.filter((q) => q !== undefined)
}
const about = (questions: { card: string }[]) => [...new Set(questions.map((q) => q.card))].sort()

describe('a card count question', () => {
  const VARIED = hundred(
    (i) => ({
      ...PSYCHIC,
      'Ultra Ball': i < 90 ? 3 : 4,
      "Boss's Orders": i % 2 ? 2 : 3,
      Switch: (i % 3) + 1,
      ...(i % 2 && { 'Rare Candy': 1 }),
      ...(i < 10 && { 'Night Stretcher': 1 }),
    }),
    () => 0,
  )
  const usual = { ...PSYCHIC, 'Ultra Ball': 3, "Boss's Orders": 2, Switch: 2 }
  const questions = countsOf(
    VARIED,
    alakazam({ ...usual, 'Rare Candy': 1, 'Night Stretcher': 1 }),
    'count',
  )

  it('asks about the cards whose count is settled enough, and no others', () => {
    expect(about(questions)).toEqual([
      'Abra',
      "Boss's Orders",
      'Buddy-Buddy Poffin',
      'Dunsparce',
      'Kadabra',
      'Poké Pad',
      'Ultra Ball',
    ])
  })

  it('has the right counts and says their share', () => {
    const ball = questions.find((q) => q.card === 'Ultra Ball')!
    expect(ball).toMatchObject({ type: 'count', difficulty: 'very hard', archetype: 'Alakazam' })
    expect(ball.answers).toEqual([3])
    expect(ball.why).toBe('90% of Alakazam decks play exactly 3.')
    expect(ball.spread).toEqual([
      { count: 3, share: 0.9 },
      { count: 4, share: 0.1 },
    ])
    const boss = questions.find((q) => q.card === "Boss's Orders")!
    expect(boss.answers).toEqual([2, 3])
    expect(boss.why).toBe('100% of Alakazam decks play 2 or 3.')
  })

  it('shows no card that under 10% of the lists play (owner, 2026-12-22)', () => {
    const shown = (playing: number) =>
      countsOf(
        hundred(
          () => PSYCHIC,
          () => 0,
        ).map((t) => ({
          ...t,
          lists: t.lists.map((l, i) =>
            i < playing ? alakazam({ ...PSYCHIC, 'Chien-Pao': 1 }) : l,
          ),
        })),
        alakazam({ ...PSYCHIC, 'Chien-Pao': 1 }),
        'count',
      ).flatMap((q) => q.cards.map((c) => c.name))
    expect(shown(9)).not.toContain('Chien-Pao')
    expect(shown(10)).toContain('Chien-Pao')
  })

  it('tells of the card that shifts the count most as a fun fact, and shows none that does (owner, 2026-12-24)', () => {
    // Of 60 lists on each day Judge goes with the 4th Ultra Ball in 20 of 30, and Dawn in 25 of 30.
    const lists = Array.from({ length: 60 }, (_, i) =>
      alakazam({
        ...PSYCHIC,
        'Psychic Energy': i + 1,
        'Ultra Ball': i < 30 ? 4 : 3,
        ...((i < 20 || i >= 50) && { Judge: 1 }),
        ...((i < 25 || i >= 55) && { Dawn: 1 }),
      }),
    )
    const newer = lists.map((l) => ({
      ...l,
      cards: [...l.cards, ...alakazam({ Switch: 1 }).cards.filter((c) => c.name === 'Switch')],
    }))
    const made = countsOf(
      [on('2026-10-20', ...lists), on('2026-12-20', ...newer)],
      alakazam({ ...PSYCHIC, 'Ultra Ball': 4, Judge: 1, Dawn: 1 }),
      'count',
    ).filter((q) => q.card === 'Ultra Ball')
    expect(made.length).toBeGreaterThan(0)
    for (const q of made) {
      expect(q.why).toBe('100% of Alakazam decks play 3 or 4.')
      expect(q.funFact).toBe('Decks with Dawn play more: 83% play 4. Without Dawn, 17% play 4.')
      expect(q.cards.map((c) => c.name)).not.toContain('Judge')
      expect(q.cards.map((c) => c.name)).not.toContain('Dawn')
    }
  })

  it('shows no card beside which the right count is wrong for over a third of the lists (owner, 2026-12-24)', () => {
    // 2 Switch in 88 of 100, but in 8 of the 20 with Judge. All on one day, so nothing older says Judge shifts it.
    const field = hundred(
      (i) => ({ ...PSYCHIC, Switch: i < 12 ? 1 : 2, ...(i < 20 && { Judge: 1 }), Dawn: 1 }),
      () => 0,
    )
    const made = countsOf(field, alakazam({ ...PSYCHIC, Switch: 2, Judge: 1, Dawn: 1 }), 'count')
    const switches = made.filter((q) => q.card === 'Switch')
    const shown = (questions: typeof made) => questions.flatMap((q) => q.cards.map((c) => c.name))
    expect(switches[0].answers).toEqual([2])
    expect(shown(switches)).toContain('Dawn')
    expect(shown(switches)).not.toContain('Judge')
    expect(shown(made)).toContain('Judge')
  })

  it('is not made of a card whose count in the list shown is not a right one', () => {
    const odd = countsOf(VARIED, alakazam({ ...usual, 'Ultra Ball': 4 }), 'count')
    expect(about(odd)).not.toContain('Ultra Ball')
    expect(about(odd)).toContain("Boss's Orders")
  })

  it('shows cards of the list with a Basic, never the one it counts', () => {
    for (const q of questions) {
      expect(q.cards).toHaveLength(5)
      expect(names(q)).not.toContain(q.card)
      expect(names(q).some((n) => n === 'Abra' || n === 'Dunsparce')).toBe(true)
    }
  })
})

describe("a deck's Stadiums (owner, 2026-12-24)", () => {
  const asked = (cards: (i: number) => Record<string, number>, of: number) => {
    const all = (i: number) => ({ ...PSYCHIC, ...cards(i) })
    return countsOf(
      hundred(all, () => 0),
      alakazam(all(of)),
      'count',
    )
  }
  const stadiums = ['Battle Cage', 'Gravity Mountain', 'Stadiums']

  it('are asked about by name when 80% of the lists with any keep to the same one', () => {
    // 90 play Battle Cage, 10 of them with a Gravity Mountain: 80 of 90 keep to it.
    const questions = asked(
      (i) => ({
        ...(i < 90 && { 'Battle Cage': 2 }),
        ...(i < 10 && { 'Gravity Mountain': 1 }),
      }),
      50,
    )
    expect(about(questions).filter((c) => stadiums.includes(c))).toEqual(['Battle Cage'])
  })

  it('are asked about together when they play more kinds, with none of them shown', () => {
    // Always two: 60 play two Battle Cage, 40 one of each.
    const questions = asked(
      (i) => ({ 'Battle Cage': i < 60 ? 2 : 1, ...(i >= 60 && { 'Gravity Mountain': 1 }) }),
      80,
    )
    expect(about(questions).filter((c) => stadiums.includes(c))).toEqual(['Stadiums'])
    const all = questions.filter((q) => q.card === 'Stadiums')
    expect(all[0].answers).toEqual([2])
    expect(all[0].why).toMatch(
      /^100% of Alakazam decks play exactly 2 Stadiums\. The ones they play: Battle Cage \(100%\), Gravity Mountain \(40%\)\./,
    )
    expect(
      all.flatMap((q) => q.cards.map((c) => c.name)).filter((n) => stadiums.includes(n)),
    ).toEqual([])
  })
})

describe('a card played in more than one kind', () => {
  const cards = () => ({ ...PSYCHIC, 'Ultra Ball': 4 })
  const abra = (others: (i: number) => number) =>
    countsOf(hundred(cards, others), alakazam(cards()), 'count').find((q) => q.card === 'Abra')!

  it('is counted in all, and shows both kinds when 10% of the lists play each', () => {
    const q = abra((i) => (i < 30 ? 1 : 0))
    expect(q.answers).toEqual([4])
    expect(q.kinds).toEqual([ABRA.usual, ABRA.teleporter])
    expect(q.why).toBe(
      '100% of Alakazam decks play exactly 4. 30% of lists play 1 of them as the Teleporter Abra.',
    )
  })

  it('names a kind from 3% of the lists, without showing it under 10%', () => {
    const q = abra((i) => (i < 2 ? 1 : i < 3 ? 2 : 0))
    expect(q.kinds).toEqual([ABRA.usual])
    expect(q.why).toContain('3% of lists play some of them as the Teleporter Abra, usually 1.')
    expect(abra((i) => (i < 2 ? 1 : 0)).why).toBe('100% of Alakazam decks play exactly 4.')
    expect(abra((i) => (i < 10 ? 1 : 0)).kinds).toEqual([ABRA.usual, ABRA.teleporter])
  })

  it('does not call a kind added where lists play it alone', () => {
    const q = abra((i) => (i < 20 ? 4 : 0))
    expect(q.kinds).toEqual([ABRA.usual, ABRA.teleporter])
    expect(q.why).toBe('100% of Alakazam decks play exactly 4.')
  })
})

describe('an Energy count question', () => {
  it('asks for one basic type or all Energy together, with a run of up to three', () => {
    // Psychic 6, 7 or 8 in a third each. In all, with the special Energy, 10 in every list.
    const cards = (i: number) => {
      const psychic = 6 + (i % 3)
      return { 'Psychic Energy': psychic, 'Telepathic Psychic Energy': 10 - psychic }
    }
    const field = hundred(cards, () => 0)
    const questions = countsOf(field, alakazam(cards(1)), 'energy')
    expect(about(questions)).toEqual(['Basic Psychic Energy', 'Energy'])
    const psychic = questions.find((q) => q.card === 'Basic Psychic Energy')!
    expect(psychic.answers).toEqual([6, 7, 8])
    expect(psychic.why).toBe('100% of Alakazam decks play 6, 7 or 8.')
    const all = questions.find((q) => q.card === 'Energy')!
    expect(all.answers).toEqual([10])
    expect(all.kinds).toEqual([])
    for (const q of questions) expect(names(q)).not.toContain('Basic Psychic Energy')
    expect(names(all).some((n) => n.endsWith('Energy'))).toBe(false)
    // A special Energy is a card with up to 4 copies: 2 to 4 is too wide, so it isn't asked.
    expect(about(countsOf(field, alakazam(cards(1)), 'count'))).not.toContain(
      'Telepathic Psychic Energy',
    )
  })

  it('does not ask for all Energy of a list with one Energy card', () => {
    const field = hundred(
      () => PSYCHIC,
      () => 0,
    )
    expect(about(countsOf(field, alakazam(PSYCHIC), 'energy'))).toEqual(['Basic Psychic Energy'])
  })
})

// 60 older lists and 40 newer. A third play Blaziken ex and its line, and of those one in ten also
// plays 4 Crushing Hammer; of the others three in four play 4.
describe('a count from a deck fact', () => {
  const BASE = { Dreepy: 4, Drakloak: 4, 'Dragapult ex': 3, 'Poké Pad': 4, Switch: 2, Crispin: 2 }
  const LINE = { Torchic: 2, Combusken: 1, 'Blaziken ex': 2 }
  const HAMMER = { 'Crushing Hammer': 4 }
  const WITH = { ...BASE, ...LINE }
  /** Told apart by their Energy. */
  const field = (made: (i: number) => Record<string, number>, build: (i: number) => string) => {
    const lists = (n: number, from: number) =>
      Array.from({ length: n }, (_, i) =>
        list(build(i), { ...made(i), 'Psychic Energy': from + i + 1 }),
      )
    return [on('2026-11-20', ...lists(60, 0)), on('2026-12-20', ...lists(40, 100))]
  }
  const hammers = (i: number) =>
    i % 3 === 0 ? { ...WITH, ...(i % 30 === 0 && HAMMER) } : { ...BASE, ...(i % 4 !== 1 && HAMMER) }
  const builds = (i: number) => (i % 3 ? 'Dragapult' : 'Dragapult Blaziken')
  const asked = (tournaments: SavedTournament[], of: SavedList) => {
    const writer = questionWriter(tournaments, db)
    const made = Array.from({ length: 60 }, (_, seed) => writer.askFact(of, seeded(seed)))
    return made.filter((q) => q !== undefined)
  }
  const blaziken = list('Dragapult Blaziken', { ...WITH, 'Psychic Energy': 7 })
  const questions = asked(field(hammers, builds), blaziken)

  it("takes the right counts from the archetype's lists with the fact's card, all builds", () => {
    expect(questions).toHaveLength(60)
    for (const q of questions)
      expect(q).toMatchObject({
        type: 'fact',
        difficulty: 'very hard',
        archetype: 'Dragapult',
        card: 'Crushing Hammer',
        otherCard: 'Blaziken ex',
        answers: [0],
      })
    // 4 of the 34 lists with it play Crushing Hammer (i = 0 and 30, in both), so 12%, and `others` of
    // the 66 without it (owner, 2026-12-22: not of all, which has those with it too).
    const others = [60, 40].flatMap((n) =>
      Array.from({ length: n }, (_, i) => i).filter((i) => i % 3 && i % 4 !== 1),
    ).length
    expect(questions[0].why).toBe(
      `Dragapult decks with Blaziken ex rarely play Crushing Hammer: 12% do. Without Blaziken ex, ${Math.round((100 * others) / 66)}% play Crushing Hammer.`,
    )
    expect(questions[0].spread.map((s) => s.count)).toEqual([0, 4])
  })

  it("shows the fact's card and what it evolves from, never what is counted", () => {
    for (const q of questions) {
      for (const name of ['Torchic', 'Combusken', 'Blaziken ex']) expect(names(q)).toContain(name)
      expect(q.cards).toHaveLength(5)
      expect(names(q)).not.toContain('Crushing Hammer')
    }
  })

  it('is not asked of a list without the card, or whose own count is not right', () => {
    const tournaments = field(hammers, builds)
    expect(asked(tournaments, list('Dragapult', { ...BASE, 'Psychic Energy': 7 }))).toEqual([])
    const odd = list('Dragapult Blaziken', { ...WITH, ...HAMMER, 'Psychic Energy': 7 })
    expect(asked(tournaments, odd)).toEqual([])
  })

  it('names all of the cards that come together, and shows none of the others', () => {
    const GROUP = { 'Terapagos ex': 1, 'Glass Trumpet': 3, 'Area Zero Underdepths': 2 }
    const grouped = field(
      (i) => ({ ...BASE, ...(i % 3 === 0 && GROUP) }),
      () => 'Mega Rayquaza',
    )
    const made = asked(grouped, list('Mega Rayquaza', { ...BASE, ...GROUP, 'Psychic Energy': 7 }))
    expect(made.length).toBeGreaterThan(0)
    for (const q of made) {
      for (const name of Object.keys(GROUP)) expect(q.why).toContain(name)
      expect(names(q).filter((n) => n in GROUP)).toEqual([q.otherCard])
      expect(q.answers).toEqual([GROUP[q.card as keyof typeof GROUP]])
      expect(names(q).some((n) => n === 'Dreepy' || n === 'Terapagos ex')).toBe(true)
    }
    const trumpet = made.find((q) => q.card === 'Glass Trumpet' && q.otherCard === 'Terapagos ex')!
    expect(trumpet.why).toContain(
      'nearly always play Glass Trumpet: 100% do. Without Terapagos ex, 0% play Glass Trumpet. With Terapagos ex, 100% play exactly 3.',
    )
  })

  it('counts one kind where the fact is about one', () => {
    const abra = (print: string) => ({ name: 'Abra', print, count: 4 })
    const made = (i: number, energy: number): SavedList => {
      const rest = {
        ...BASE,
        ...(i % 3 === 0 && { 'Fezandipiti ex': 1 }),
        'Psychic Energy': energy,
      }
      const l = list('Alakazam', rest)
      return { ...l, cards: [...l.cards, abra(i % 3 ? ABRA.usual : ABRA.teleporter)] }
    }
    const lists = (n: number, from: number) =>
      Array.from({ length: n }, (_, i) => made(i, from + i))
    const kinds = asked(
      [on('2026-11-20', ...lists(60, 1)), on('2026-12-20', ...lists(40, 101))],
      made(0, 7),
    )
    const q = kinds.find((k) => k.card === 'Abra')!
    expect(q).toMatchObject({ oneKind: true, kinds: [ABRA.teleporter], answers: [4] })
    expect(q.why).toContain('nearly always play Teleporter Abra')
  })

  it('is never that a deck with one ACE SPEC plays no other (owner, 2026-12-22)', () => {
    const aces = field(
      (i) => ({ ...BASE, [i % 3 ? 'Unfair Stamp' : "Hero's Cape"]: 1 }),
      () => 'Mega Rayquaza',
    )
    const cape = list('Mega Rayquaza', { ...BASE, "Hero's Cape": 1, 'Psychic Energy': 7 })
    expect(asked(aces, cape)).toEqual([])
  })
})

// Mega Rayquaza: 60 older lists and 40 newer, told apart by their Energy, each a third with a group
// of three cards. Two more decks make some cards popular elsewhere.
describe('a tech question', () => {
  const BASE = { Dreepy: 4, Drakloak: 4, 'Dragapult ex': 3, 'Poké Pad': 4, Switch: 2, Crispin: 2 }
  const GROUP = { 'Terapagos ex': 1, 'Glass Trumpet': 3, 'Area Zero Underdepths': 2 }
  const POPULAR = { Solrock: 2, Judge: 2, 'Fighting Gong': 4, 'Jumbo Ice Cream': 1, Lunatone: 2 }
  type Cards = Record<string, number>
  /** `i` is 0 to 59 for the older lists, 60 to 99 for the newer. */
  const own = (made: (i: number) => Cards) =>
    Array.from({ length: 100 }, (_, i) =>
      list('Mega Rayquaza', { ...BASE, ...made(i), 'Psychic Energy': i + 1 }),
    )
  const others = [
    ...times(60, list('Alakazam', { Abra: 4, ...POPULAR })),
    ...times(60, list('Crustle', { Dwebble: 4, ...POPULAR, 'Tasty Rice Ball': 4 })),
  ]
  const field = (made: (i: number) => Cards, extra: SavedList[] = []) => {
    const lists = own(made)
    return [
      on('2026-11-20', ...lists.slice(0, 60)),
      on('2026-12-20', ...lists.slice(60), ...others, ...extra),
    ]
  }
  const asked = (
    tournaments: SavedTournament[],
    cards: Cards,
    sort: 'goes-with' | 'might-play',
    archetype = 'Mega Rayquaza',
  ) => {
    const writer = questionWriter(tournaments, db)
    const of = list(archetype, { ...BASE, ...cards, 'Psychic Energy': 7 })
    return Array.from({ length: 80 }, (_, seed) => writer.askTech(of, sort, seeded(seed))).filter(
      (q) => q !== undefined,
    )
  }
  const wrongOf = (questions: ReturnType<typeof asked>) =>
    new Set(questions.flatMap((q) => q.choices.map((c) => c.name).filter((n) => n !== q.answer)))

  // Of the 34 lists with the group: none play Crushing Hammer or Air Balloon, 4 (12%) Night
  // Stretcher, 5 (15%) Energy Switch. All four are techs.
  const planted = (i: number): Cards => {
    const group = i % 3 === 0
    return {
      ...(group && GROUP),
      ...(i % 3 === 1 && { 'Crushing Hammer': 2 }),
      ...(i % 3 === 2 && { 'Air Balloon': 1 }),
      ...((group ? i < 12 : i % 6 === 1) && { 'Night Stretcher': 1 }),
      ...((group ? i < 15 : i % 6 === 2) && { 'Energy Switch': 1 }),
    }
  }

  describe('"What goes with it?"', () => {
    const questions = asked(field(planted), GROUP, 'goes-with')

    it('shows a tech, and the card that a deck fact says comes with it is right', () => {
      expect(questions).toHaveLength(80)
      for (const q of questions) {
        expect(q).toMatchObject({ type: 'tech', difficulty: 'hard', archetype: 'Mega Rayquaza' })
        expect(sortOf(q)).toBe('goes-with')
        expect(Object.keys(GROUP)).toContain(q.answer)
        expect(q.card).toBe(q.answer)
        expect(q.evidence!.older).toMatchObject({ lists: 20, share: 1, of: 60 })
        // The tech and usual cards: none of its group, no other tech.
        expect(names(q).filter((n) => n in GROUP)).toEqual([q.otherCard])
        expect(q.otherCard).not.toBe(q.answer)
        for (const n of names(q))
          expect([...Object.keys(BASE), 'Basic Psychic Energy', q.otherCard]).toContain(n)
      }
    })

    it('shows the tech anywhere among the cards, so its place gives nothing away (owner)', () => {
      const places = new Set(questions.map((q) => names(q).indexOf(q.otherCard!)))
      expect(places.size).toBeGreaterThan(2)
    })

    it("never offers the deck's own Pokémon (owner, 2026-12-22)", () => {
      // Mega Greninja ex is a tech the group never comes with, but Greninja has it in its name.
      const with3 = (i: number): Cards => ({
        ...planted(i),
        ...(i % 6 === 1 && { 'Mega Greninja ex': 1 }),
      })
      const of = (archetype: string) => {
        const tournaments = field(with3).map((t) => ({
          ...t,
          lists: t.lists.map((l) => (l.archetype === 'Mega Rayquaza' ? { ...l, archetype } : l)),
        }))
        return wrongOf(asked(tournaments, GROUP, 'goes-with', archetype))
      }
      expect(of('Mega Rayquaza')).toContain('Mega Greninja ex')
      expect(of('Greninja')).toContain('Crushing Hammer')
      expect(of('Greninja')).not.toContain('Mega Greninja ex')
    })

    it('offers four choices, the wrong ones techs in 12% or less of the lists with it', () => {
      for (const q of questions) {
        expect(new Set(q.choices.map((c) => c.name)).size).toBe(4)
        expect(q.choices.find((c) => c.name === q.answer)!.share).toBe(1)
      }
      expect(wrongOf(questions)).toEqual(
        new Set(['Crushing Hammer', 'Air Balloon', 'Night Stretcher']),
      )
    })

    it('gives the share and names the whole group', () => {
      const q = questions.find(
        (q) => q.otherCard === 'Terapagos ex' && q.answer === 'Glass Trumpet',
      )!
      expect(q.why).toMatch(/Terapagos ex comes with .*(Glass Trumpet|Area Zero Underdepths) and /)
      expect(q.why).toContain('Area Zero Underdepths')
      expect(q.why).toContain(
        'nearly always play Glass Trumpet: 100% do. Without Terapagos ex, 0% play Glass Trumpet.',
      )
    })

    it('is not asked without three wrong choices, a deck fact, or the tech in the list', () => {
      const few = (i: number) => {
        const { 'Air Balloon': _, ...rest } = planted(i)
        return rest
      }
      expect(asked(field(few), GROUP, 'goes-with')).toEqual([])
      // The newer lists don't bear it out.
      const older = (i: number): Cards =>
        i < 60 ? planted(i) : { ...planted(i + 1), ...(i % 3 === 0 && { 'Terapagos ex': 1 }) }
      expect(
        asked(field(older), GROUP, 'goes-with').filter((q) => q.otherCard === 'Terapagos ex'),
      ).toEqual([])
      expect(asked(field(planted), {}, 'goes-with')).toEqual([])
    })

    it('does not offer a card the list shown plays', () => {
      expect(asked(field(planted), { ...GROUP, 'Air Balloon': 1 }, 'goes-with')).toEqual([])
    })
  })

  describe('"What might it play?"', () => {
    const questions = asked(field(planted), GROUP, 'might-play')

    it('has one tech of the archetype, and cards popular in other decks', () => {
      expect(questions).toHaveLength(80)
      for (const q of questions) {
        expect(q).toMatchObject({ type: 'tech', difficulty: 'easy', archetype: 'Mega Rayquaza' })
        expect(sortOf(q)).toBe('might-play')
        expect(q.otherCard).toBeUndefined()
        expect(Object.keys(GROUP)).toContain(q.answer)
        expect(q.choices).toHaveLength(4)
        // Nothing shown is a tech.
        for (const n of names(q))
          expect([...Object.keys(BASE), 'Basic Psychic Energy']).toContain(n)
      }
      // Tasty Rice Ball is in one deck only.
      expect(wrongOf(questions)).toEqual(new Set(Object.keys(POPULAR)))
    })

    it('names the whole group, how often each comes with it, and it with each (owner)', () => {
      const { why } = questions.find((q) => q.answer === 'Terapagos ex')!
      expect(why).toContain('In Mega Rayquaza decks, Terapagos ex comes with ')
      expect(why).toMatch(/Glass Trumpet \(100%\)/)
      expect(why).toMatch(/[Ii]f you see Glass Trumpet, 100% (play Terapagos ex|do)/)
      for (const name of Object.keys(GROUP)) expect(why).toContain(name)
      const [alone] = asked(field(planted), { 'Crushing Hammer': 2 }, 'might-play')
      expect(alone.why).toBe('')
    })

    it('counts a card in 5 to 40% of the distinct lists as a tech', () => {
      const answers = (lists: number, extra: SavedList[] = []) =>
        asked(
          field((i) => ({ ...(i < lists && { 'Crushing Hammer': 2 }) }), extra),
          { 'Crushing Hammer': 2 },
          'might-play',
        ).length
      expect(answers(4)).toBe(0)
      expect(answers(5)).toBe(80)
      expect(answers(40)).toBe(80)
      expect(answers(41)).toBe(0)
      // The first list, copied 50 times, is still one list.
      const copy = list('Mega Rayquaza', { ...BASE, 'Crushing Hammer': 2, 'Psychic Energy': 1 })
      expect(answers(40, times(50, copy))).toBe(80)
      expect(answers(4, times(50, copy))).toBe(0)
    })

    it('offers a wrong choice only in 1% or less of the lists, copied ones each time', () => {
      const offered = (judges: number, extra: SavedList[] = []) =>
        wrongOf(
          asked(
            field((i) => ({ ...planted(i), ...(i < judges && { Judge: 1 }) }), extra),
            GROUP,
            'might-play',
          ),
        ).has('Judge')
      expect(offered(1)).toBe(true)
      expect(offered(2)).toBe(false)
      const copy = list('Mega Rayquaza', { ...BASE, ...planted(0), Judge: 1, 'Psychic Energy': 1 })
      expect(offered(1, times(5, copy))).toBe(false)
    })

    it('tells an evolution line by its last Pokémon, shown with none of it', () => {
      const line = { Torchic: 2, Combusken: 1, 'Blaziken ex': 2 }
      const made = asked(
        field((i) => (i % 3 ? {} : line)),
        line,
        'might-play',
      )
      expect(new Set(made.map((q) => q.answer))).toEqual(new Set(['Blaziken ex']))
    })

    it('counts Dragapult builds together', () => {
      const rename = (l: SavedList, i: number) => ({
        ...l,
        archetype: i % 3 ? 'Dragapult' : 'Dragapult Blaziken',
      })
      const lists = own(planted).map(rename)
      const t = [
        on('2026-11-20', ...lists.slice(0, 60)),
        on('2026-12-20', ...lists.slice(60), ...others),
      ]
      const [q] = asked(t, GROUP, 'might-play', 'Dragapult Blaziken')
      expect(q.archetype).toBe('Dragapult')
      expect(q.choices.find((c) => c.name === q.answer)!.share).toBeCloseTo(0.34)
    })
  })

  it('tells the two ways apart: what a tech comes with can be seen without it', () => {
    // Terapagos ex is in 34 lists, all with Glass Trumpet, which 17 more play: 34 of 51 is 67%.
    const lists = field((i) => ({
      ...(i % 3 === 0 && { 'Terapagos ex': 1 }),
      ...((i % 3 === 0 || i % 6 === 1) && { 'Glass Trumpet': 3 }),
    }))
    const [q] = asked(lists, { 'Terapagos ex': 1, 'Glass Trumpet': 3 }, 'might-play')
    expect(q.answer).toBe('Terapagos ex')
    expect(q.why).toBe(
      'In Mega Rayquaza decks, Terapagos ex comes with Glass Trumpet (100%). If you see Glass Trumpet, 67% play Terapagos ex.',
    )
  })

  it('is written in both sorts, as many as asked for', () => {
    const lists = field(planted).map((t) => ({
      ...t,
      lists: t.lists.flatMap((l) => (l.archetype === 'Mega Rayquaza' ? times(5, l) : [])),
    }))
    const withOthers = [...lists, on('2026-12-20', ...others)]
    const { questions } = writeQuestions(withOthers, db, { seed: 1, count: 5, repeats: true })
    const sorts = questions.map(sortOf)
    expect(sorts.filter((s) => s === 'goes-with')).toHaveLength(5)
    expect(sorts.filter((s) => s === 'might-play')).toHaveLength(5)
  })
})
