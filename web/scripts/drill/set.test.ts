// @vitest-environment node
// Made-up lists of real cards → the set of drill questions for a day, or why there is none
// (docs/decklist-drilling.md, "The server" and "The daily job"). The field below can be asked every
// type of question; how often each deck is played is worked out by hand beside it.

import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { SavedList, SavedTournament } from '../decklists/standings.ts'
import { questionWriter } from './questions.ts'
import {
  buildSet,
  type DrillSet,
  misfitLine,
  reportText,
  type SetQuestion,
  writeSet,
} from './set.ts'

const db = new CardDb(
  JSON.parse(
    readFileSync(new URL('../../public/data/cards.json', import.meta.url), 'utf8'),
  ) as CardData,
)

type Cards = Record<string, number>
const list = (archetype: string | null, cards: Cards): SavedList => ({
  placing: 1,
  archetype,
  cards: Object.entries(cards).map(([name, count]) => ({
    name,
    print: db.cardsByName(name)[0].id,
    count,
  })),
})
const times = (n: number, l: SavedList) => Array.from({ length: n }, () => l)
const on = (date: string, lists: SavedList[]): SavedTournament => ({
  form: 2,
  date: `${date}T18:00:00.000Z`,
  players: lists.length,
  lists,
})

const GROUP = { 'Terapagos ex': 1, 'Glass Trumpet': 3, 'Area Zero Underdepths': 2 }
/** Mega Rayquaza's 100 lists: a third play the group of three, never with Crushing Hammer or Air
 *  Balloon and rarely with Night Stretcher. Each plays one of two ACE SPECs. */
const rayquaza = (i: number): Cards => ({
  Dreepy: 4,
  Drakloak: 4,
  'Dragapult ex': 3,
  'Fezandipiti ex': 1,
  'Mega Rayquaza ex': 3,
  'Poké Pad': 4,
  Switch: 2,
  Crispin: 2,
  'Ultra Ball': 4,
  ...(i % 3 === 0 && GROUP),
  ...(i % 3 === 1 && { 'Crushing Hammer': 2 }),
  ...(i % 3 === 2 && { 'Air Balloon': 1 }),
  ...((i % 3 === 0 ? i < 12 : i % 6 === 1) && { 'Night Stretcher': 1 }),
  [i % 2 ? 'Unfair Stamp' : "Hero's Cape"]: 1,
  'Psychic Energy': 5 + (i % 2),
  // Tells the lists apart without changing what can be asked.
  'Fire Energy': i + 1,
})
/** Popular in the three other decks, and never in Mega Rayquaza. */
const POPULAR = { Solrock: 2, Lunatone: 2, Judge: 2, 'Fighting Gong': 4, 'Jumbo Ice Cream': 1 }
const OTHERS = { ...POPULAR, 'Fezandipiti ex': 1, 'Buddy-Buddy Poffin': 4, "Boss's Orders": 3 }
const ALAKAZAM = {
  ...OTHERS,
  Abra: 4,
  Kadabra: 4,
  Alakazam: 4,
  'Rare Candy': 3,
  'Psychic Energy': 7,
}
const LUCARIO = {
  ...OTHERS,
  Riolu: 4,
  'Mega Lucario ex': 3,
  'Energy Switch': 3,
  'Fighting Energy': 12,
}
const CRUSTLE = { ...OTHERS, Dwebble: 4, Crustle: 4, 'Bug Catching Set': 4, 'Grass Energy': 9 }

/** Lately 1,000 entries: Mega Rayquaza 40%, Alakazam 30%, Mega Lucario 20%, Crustle 10%. */
const SHARES = { 'Mega Rayquaza': 0.4, Alakazam: 0.3, 'Mega Lucario': 0.2, Crustle: 0.1 }
const copies = (from: number, to: number) =>
  Array.from({ length: to - from }, (_, i) =>
    times(10, list('Mega Rayquaza', rayquaza(from + i))),
  ).flat()
const FIELD = [
  on('2026-11-20', copies(0, 60)),
  on('2026-12-20', [
    ...copies(60, 100),
    ...times(300, list('Alakazam', ALAKAZAM)),
    ...times(200, list('Mega Lucario', LUCARIO)),
    ...times(100, list('Crustle', CRUSTLE)),
  ]),
]

const DAY = '2026-12-21'
const SMALL = { questions: 1, archetypes: 1 }
const made = (tournaments: SavedTournament[]) => {
  const built = buildSet(tournaments, db, { day: DAY, seed: 1, least: SMALL })
  if ('refused' in built) throw new Error(built.refused)
  return built
}
const { set, report } = made(FIELD)
const thingOf = (q: SetQuestion) => [q.type, q.archetype, q.card, q.otherCard].join('|')
const shown = (q: SetQuestion) =>
  q.question.cards
    .map((c) => c.print)
    .sort()
    .join()
const things = Map.groupBy(set.questions, thingOf)

describe('the questions of a set', () => {
  it('say what they are about', () => {
    const one = (type: string, card: string | null, otherCard: string | null) =>
      set.questions.find((q) => q.type === type && q.card === card && q.otherCard === otherCard)
    expect(one('archetype', null, null)).toBeDefined()
    expect(one('count', "Boss's Orders", null)).toMatchObject({
      difficulty: 'very hard',
      question: { answers: [3] },
    })
    expect(one('energy', 'Basic Grass Energy', null)).toMatchObject({
      archetype: 'Crustle',
      question: { answers: [9] },
    })
    // A deck fact: the group comes together, always with 3 Glass Trumpet.
    expect(one('fact', 'Glass Trumpet', 'Terapagos ex')).toMatchObject({
      archetype: 'Mega Rayquaza',
      difficulty: 'very hard',
      question: { answers: [3] },
    })
    // The two tech questions, told apart by the other card.
    expect(one('tech', 'Glass Trumpet', 'Terapagos ex')).toMatchObject({
      difficulty: 'hard',
      question: { answers: ['Glass Trumpet'] },
    })
    expect(one('tech', 'Glass Trumpet', null)).toMatchObject({ difficulty: 'easy' })
  })

  it('save a kind by its print where a deck fact is about one', () => {
    const [usual, other] = ['MEG-54', 'TWM-80']
    const abra = (l: SavedList, i: number): SavedList => ({
      ...l,
      cards: [
        ...l.cards.filter((c) => c.name !== 'Switch'),
        { name: 'Abra', print: Math.floor(i / 10) % 3 ? usual : other, count: 4 },
      ],
    })
    const kinds = FIELD.map((t) => ({
      ...t,
      lists: t.lists.map((l, i) => (l.archetype === 'Mega Rayquaza' ? abra(l, i) : l)),
    }))
    const about = made(kinds).set.questions.filter((q) => q.type === 'fact' && q.card === other)
    expect(about.length).toBeGreaterThan(0)
    for (const q of about) expect(q.question).toMatchObject({ kinds: [other], oneKind: true })
  })

  it('are 5 for each thing, with different cards shown, and an archetype 5 of each difficulty, from a mulligan too', () => {
    const short = new Set(
      report.short.map((s) => [s.type, s.archetype, s.card, s.otherCard].join('|')),
    )
    expect(things.size).toBeGreaterThan(40)
    for (const [thing, questions] of things) {
      expect(new Set(questions.map((q) => `${q.difficulty} ${shown(q)}`)).size).toBe(
        questions.length,
      )
      if (!short.has(thing))
        expect(questions).toHaveLength(/^(archetype|mulligan)/.test(thing) ? 15 : 5)
    }
    const alakazam = (difficulty: string) =>
      things.get('archetype|Alakazam||')!.filter((q) => q.difficulty === difficulty)
    expect(alakazam('medium')).toHaveLength(5)
    // None is hard: Abra is in no other deck, so one card tells it, and two of the four decks are played less.
    expect(alakazam('hard')).toHaveLength(0)
    expect(alakazam('easy')).toHaveLength(5)
  })

  it('say how well the cards fit each choice, or each right answer without choices', () => {
    const archetype = set.questions.filter((q) => q.type === 'archetype')
    for (const { difficulty, question } of archetype) {
      const { choices, answers, odds } = question
      expect(odds).toHaveLength((difficulty === 'easy' ? choices! : answers).length)
      if (difficulty !== 'easy') continue
      const best = (choices as string[])[odds!.indexOf(Math.max(...odds!))]
      expect(answers).toEqual([best])
    }
  })

  it('are of a mulligan too, at each difficulty: a thing of its own, with no Basic shown', () => {
    const mulligan = set.questions.filter((q) => q.type === 'mulligan')
    expect(new Set(mulligan.map((q) => q.difficulty))).toEqual(new Set(['easy', 'medium', 'hard']))
    for (const q of mulligan) {
      expect([q.card, q.otherCard]).toEqual([null, null])
      expect(q.question.choices?.length).toBe(q.difficulty === 'easy' ? 4 : undefined)
      for (const { print } of q.question.cards)
        expect(db.cardOfPrint(print)).not.toMatchObject({ stage: 'Basic' })
    }
    const all = made(FIELD).report.short.filter((s) => s.type === 'mulligan')
    for (const s of all)
      expect(reportText({ ...report, short: [s] })).toContain(
        `${s.archetype}: which deck from a mulligan, ${s.difficulty} (${s.made})`,
      )
  })

  it('never ask about one ACE SPEC beside another', () => {
    for (const q of set.questions) expect(q.question.why).not.toContain('ACE SPEC')
  })

  it('are listed when there are fewer than 5', () => {
    // By hand: 5 different cards are shown, and beside what is counted Crustle has only 5. So each of
    // its counts can be asked with one set of cards only.
    const few = {
      Dwebble: 4,
      Crustle: 4,
      Judge: 4,
      'Fighting Gong': 4,
      Solrock: 4,
      'Grass Energy': 9,
    }
    const [older, newer] = FIELD
    const lists = newer.lists.map((l) => (l.archetype === 'Crustle' ? list('Crustle', few) : l))
    const small = made([older, { ...newer, lists }])
    expect(small.report.short).toContainEqual({
      type: 'count',
      archetype: 'Crustle',
      card: 'Judge',
      otherCard: null,
      difficulty: 'very hard',
      made: 1,
    })
    expect(
      small.set.questions.filter((q) => q.archetype === 'Crustle' && q.card === 'Judge'),
    ).toHaveLength(1)
    expect(reportText(small.report)).toContain('Crustle: how many Judge (1)')
  })
})

describe('why the deck picked is wrong', () => {
  const asked = set.questions.filter((q) => q.type === 'archetype' || q.type === 'mulligan')

  it('is in the set for every deck that can be picked and is not right', () => {
    expect(set.decks).toEqual(Object.keys(SHARES).sort())
    const wrong: string[] = []
    for (const q of asked)
      for (const deck of set.decks) {
        const line = misfitLine(set, q, deck, db)
        const isRight = (q.question.answers as string[]).includes(deck)
        if (isRight ? line !== undefined : !line?.startsWith(`Not ${deck}: `))
          wrong.push(`${q.type} ${q.difficulty} ${q.archetype}, ${deck}: ${line}`)
      }
    expect(asked.length).toBeGreaterThan(50)
    expect(wrong).toEqual([])
    for (const q of set.questions)
      if (!asked.includes(q)) expect(misfitLine(set, q, 'Crustle', db)).toBeUndefined()
  })

  it('says the shares the lists have', () => {
    // By hand: Crustle's lists all play 4 Bug Catching Set, and no other deck's do.
    const q = asked.find(
      (q) =>
        q.archetype === 'Crustle' &&
        q.question.cards.some((c) => db.cardOfPrint(c.print)!.name === 'Bug Catching Set') &&
        q.question.cards.every((c) => db.cardOfPrint(c.print)!.name !== 'Basic Grass Energy'),
    )!
    expect(misfitLine(set, q, 'Alakazam', db)).toBe(
      'Not Alakazam: none of its lists play Bug Catching Set (100% of Crustle lists do).',
    )
  })

  it('leaves a deck with under 20 entries out of the names to pick', () => {
    const [older, newer] = FIELD
    const few = (n: number) => ({
      ...newer,
      lists: [...newer.lists, ...times(n, list('Few', { ...CRUSTLE, Dawn: 4 }))],
    })
    expect(questionWriter([older, few(19)], db).decks).not.toContain('Few')
    expect(questionWriter([older, few(20)], db).decks).toContain('Few')
  })
})

describe('the mixed batches', () => {
  const batches = set.batches.map((b) => b.map((i) => set.questions[i]))

  it('are 20 different questions, with every type and difficulty in each', () => {
    expect(batches).toHaveLength(100)
    for (const batch of batches) {
      expect(batch).toHaveLength(20)
      expect(new Set(batch).size).toBe(20)
      expect(new Set(batch.map((q) => q.type))).toEqual(
        new Set(['archetype', 'mulligan', 'count', 'energy', 'fact', 'tech']),
      )
      expect(new Set(batch.map((q) => q.difficulty))).toEqual(
        new Set(['easy', 'medium', 'hard', 'very hard']),
      )
      // Owner, 2026-12-23: 2 from a mulligan, in place of 2 of the 8 others.
      const of = (type: string) => batch.filter((q) => q.type === type).length
      expect([of('archetype'), of('mulligan')]).toEqual([6, 2])
    }
  })

  it('have each archetype as often as it is played', () => {
    const all = batches.flat()
    for (const [archetype, share] of Object.entries(SHARES)) {
      const here = all.filter((q) => q.archetype === archetype).length / all.length
      expect(Math.abs(here - share)).toBeLessThan(0.02)
    }
  })

  it('weigh every Dragapult build together where a question is about them all', () => {
    // Mega Rayquaza's lists as two builds of Dragapult, still 40% between them.
    const lists = (t: SavedTournament) =>
      t.lists.map((l, i) =>
        l.archetype === 'Mega Rayquaza'
          ? { ...l, archetype: Math.floor(i / 10) % 4 ? 'Dragapult' : 'Dragapult Blaziken' }
          : l,
      )
    const { set } = made(FIELD.map((t) => ({ ...t, lists: lists(t) })))
    const all = set.batches.flat().map((i) => set.questions[i].archetype)
    const share = all.filter((a) => a.startsWith('Dragapult')).length / all.length
    expect(Math.abs(share - 0.4)).toBeLessThan(0.02)
    expect(all).toContain('Dragapult Blaziken')
  })

  it('do not always come in the same order of types', () => {
    expect(new Set(batches.map((b) => b[0].type)).size).toBeGreaterThan(1)
  })
})

describe('the same lists', () => {
  it('give the same set for the same seed, and another for another', () => {
    const again = (seed: number) => buildSet(FIELD, db, { day: DAY, seed, least: SMALL })
    expect(again(1)).toEqual({ set, report })
    expect(again(2)).not.toEqual({ set, report })
  })
})

describe('a set is refused', () => {
  const refusal = (tournaments: SavedTournament[], least = SMALL) => {
    const built = buildSet(tournaments, db, { day: DAY, seed: 1, least })
    return 'refused' in built ? built.refused : undefined
  }

  it('with too few questions or archetypes, saying how many', () => {
    const n = set.questions.length
    expect(refusal(FIELD, { questions: n, archetypes: 4 })).toBeUndefined()
    expect(refusal(FIELD, { questions: n + 1, archetypes: 4 })).toBe(
      `Too few questions: ${n}, and a set needs ${n + 1}.`,
    )
    expect(refusal(FIELD, { questions: 1, archetypes: 5 })).toBe(
      'Too few archetypes: 4, and a set needs 5.',
    )
    expect(refusal([])).toBe('Too few archetypes: 0, and a set needs 1.')
  })

  it('without a type of question', () => {
    // Only decks of one list each: nothing to find a deck fact or a tech in.
    const plain = FIELD[1].lists.filter((l) => l.archetype !== 'Mega Rayquaza')
    const fourth = times(100, list('Greninja', { ...OTHERS, Froakie: 4, 'Water Energy': 8 }))
    expect(refusal([on('2026-12-20', [...plain, ...fourth])])).toBe(
      'No questions of these types: fact, tech.',
    )
  })
})

describe('the file of a set', () => {
  let dir: string
  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), 'drill-set-'))
  })
  afterEach(() => rmSync(dir, { recursive: true }))
  const write = (tournaments: SavedTournament[], least = SMALL) =>
    writeSet(join(dir, 'set.json'), tournaments, db, { day: DAY, seed: 1, least })
  const text = () => readFileSync(join(dir, 'set.json'), 'utf8')

  it('is the set, and its size is told', () => {
    const wrote = write(FIELD)
    expect(JSON.parse(text())).toEqual(set)
    expect(wrote).toEqual({ report, bytes: Buffer.byteLength(text()) })
    expect(readdirSync(dir)).toEqual(['set.json'])
  })

  it('is left alone when the new set is refused', () => {
    writeFileSync(join(dir, 'set.json'), 'the last one')
    expect(write(FIELD, { questions: 1e6, archetypes: 1 })).toHaveProperty('refused')
    expect(text()).toBe('the last one')
    expect(readdirSync(dir)).toEqual(['set.json'])
  })

  it('has no whole list, player, placing or share of the field', () => {
    // What a list or tournament might carry by mistake, each easy to find.
    const marked = FIELD.map((t) => ({
      ...t,
      players: 7654321,
      name: 'Marked Open',
      lists: t.lists.map((l) => ({ ...l, placing: 8765432, player: 'Marked Player' })),
    }))
    write(marked)
    expect(text()).not.toMatch(/7654321|8765432|Marked/)
    const saved = JSON.parse(text()) as DrillSet
    // Every field there is. A new one belongs here only once it is known to give none of these away.
    const keys = new Set<string>()
    JSON.stringify(saved, (key, value: unknown) => {
      if (key && !/^\d+$/.test(key)) keys.add(key)
      return value
    })
    expect([...keys].sort()).toEqual(
      [
        ...['day', 'decks', 'source', 'questions', 'batches'],
        ...['tournaments', 'from', 'to'],
        ...['type', 'archetype', 'card', 'otherCard', 'difficulty', 'question', 'made'],
        ...['cards', 'print', 'count', 'choices', 'name', 'answers', 'why', 'funFact', 'kinds'],
        // How it was made: shares within one archetype, or the odds from the cards shown.
        // Why another deck is wrong: shares of the cards shown alone.
        ...['misfits'],
        ...['odds', 'spread', 'share', 'shares', 'evidence', 'older', 'newer', 'lists', 'all'],
      ].sort(),
    )
    for (const q of saved.questions) {
      expect(q.question.cards.length).toBeLessThanOrEqual(10)
      expect(q.question.cards.reduce((n, c) => n + c.count, 0)).toBeLessThan(30)
    }
  })
})

describe('the report', () => {
  it('says how many questions of each type and archetype there are', () => {
    const count = (type: string, archetype: string) =>
      set.questions.filter((q) => q.type === type && q.archetype === archetype).length
    expect(report.archetypes.map((a) => a.archetype)).toEqual(Object.keys(SHARES).sort())
    for (const { archetype, made } of report.archetypes)
      for (const [type, n] of Object.entries(made)) expect(n).toBe(count(type, archetype))
    const line = reportText(report)
      .split('\n')
      .find((l) => l.includes('Crustle:'))!
    expect(line).toContain(`archetype ${count('archetype', 'Crustle')}`)
    expect(line).toContain(`count ${count('count', 'Crustle')}`)
  })
})
