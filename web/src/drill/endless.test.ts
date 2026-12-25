// Endless's score and its misses, over made-up questions. The gaps are the ones in docs/decklist-drilling.md,
// "Missed answers come back": 5 questions, then 1, 3, 7 and 21 days.
import { beforeEach, describe, expect, it } from 'vitest'
import {
  askFor,
  decksToAsk,
  dueQuestion,
  type EndlessBatch,
  type EndlessHistory,
  keyOf,
  NO_STOCK,
  NOTHING_YET,
  readEndless,
  saveEndless,
  type Stock,
  withAnswer,
  withBatch,
  withDailyAnswer,
  withoutGone,
} from './endless.ts'
import type { Drill } from './question.ts'

const DAY = 864e5
const NOW = new Date('2026-12-24T12:00:00').getTime()
const count = (archetype: string, card: string, prints: string, answers = [2]): Drill => ({
  type: 'count',
  archetype,
  card,
  otherCard: null,
  difficulty: 'very hard',
  question: {
    cards: prints.split(' ').map((print) => ({ print, count: 1 })),
    answers,
    why: '',
  },
})
const deck = (archetype: string, prints: string): Drill => ({
  ...count(archetype, '', prints),
  type: 'archetype',
  card: null,
  difficulty: 'easy',
  question: { cards: [{ print: prints, count: 1 }], answers: [archetype], why: '' },
})
const judge = count('Crustle', 'Judge', 'A-1')
const judgeAgain = count('Crustle', 'Judge', 'A-2')
const switches = count('Crustle', 'Switch', 'A-3')
const poffin = count('Dragapult', 'Poffin', 'A-4')
const crustle = deck('Crustle', 'A-5')
const stock: Stock = {
  queue: [],
  about: { 'count|Crustle|Judge|': [judge, judgeAgain], 'count|Gone|Judge|': [] },
}
const answerNew = (h: EndlessHistory, times: number, now = NOW) => {
  for (let i = 0; i < times; i++) h = withAnswer(h, poffin, 2, now)
  return h
}
const due = (h: EndlessHistory, now = NOW, sinceRepeat = 9) =>
  dueQuestion(stock, h, sinceRepeat, now)

describe('the score', () => {
  it('counts right answers, all answers and the streak, and each day apart', () => {
    let h = answerNew(NOTHING_YET, 2)
    expect(h).toMatchObject({ right: 2, answered: 2, streak: 2 })
    h = withAnswer(h, judge, 4, NOW + DAY)
    expect(h).toMatchObject({ right: 2, answered: 3, streak: 0 })
    expect(h.days).toEqual({
      '2026-12-24': { right: 2, answered: 2 },
      '2026-12-25': { right: 0, answered: 1 },
    })
  })

  it("leaves a daily's answers out, but not its misses", () => {
    expect(withDailyAnswer(NOTHING_YET, judge, 2, NOW)).toBe(NOTHING_YET)
    const h = withDailyAnswer(NOTHING_YET, judge, 4, NOW)
    expect(h).toMatchObject({ right: 0, answered: 0, streak: 0 })
    expect(due(answerNew(h, 5))).toBeDefined()
  })
})

describe('what was missed', () => {
  const missed = withAnswer(NOTHING_YET, judge, 4, NOW)

  it('comes back 5 questions later, with other cards shown', () => {
    expect(due(answerNew(missed, 3))).toBeUndefined()
    expect(due(answerNew(missed, 4))).toBe(judgeAgain)
  })

  it('then after 1, 3, 7 and 21 days, and is learned after the last', () => {
    let h = withAnswer(answerNew(missed, 5), judgeAgain, 2, NOW)
    let at = NOW
    for (const days of [1, 3, 7, 21]) {
      expect(due(h, at + days * DAY - 1), `just before ${days} days`).toBeUndefined()
      at += days * DAY
      expect(due(h, at), `after ${days} days`).toBeDefined()
      h = withAnswer(h, judge, 2, at)
    }
    expect(h.misses).toEqual([])
  })

  it('starts over when missed again, and stays put when right before it is due', () => {
    const day = withAnswer(answerNew(missed, 5), judgeAgain, 2, NOW)
    expect(withAnswer(day, judge, 2, NOW + 1).misses).toEqual(day.misses)
    const again = withAnswer(day, judge, 4, NOW + DAY)
    expect(again.misses).toHaveLength(1)
    expect(due(answerNew(again, 4), NOW + DAY)).toBeDefined()
  })

  it('starts over when what was right no longer is', () => {
    let h = withAnswer(answerNew(missed, 5), judgeAgain, 2, NOW)
    h = withAnswer(h, judge, 2, NOW + DAY)
    // Due in 3 days, with 0 right by then: right again counts as the first time.
    h = withAnswer(h, count('Crustle', 'Judge', 'A-9', [0]), 0, NOW + 4 * DAY)
    expect(due(h, NOW + 5 * DAY)).toBeDefined()
  })

  it('leaves at least two new questions between those that come back', () => {
    const h = answerNew(missed, 5)
    expect(due(h, NOW, 1)).toBeUndefined()
    expect(due(h, NOW, 2)).toBeDefined()
  })

  it('waits while the filter leaves it out', () => {
    const h = answerNew(missed, 5)
    expect(due({ ...h, filter: { deck: 'Dragapult' } })).toBeUndefined()
    expect(due({ ...h, filter: { deck: 'Crustle' } })).toBeDefined()
  })

  it('is dropped 30 days after it was due when nothing asks about it', () => {
    const gone = withAnswer(NOTHING_YET, count('Gone', 'Judge', 'A-1'), 4, NOW)
    expect(withoutGone(gone, stock, NOW + 29 * DAY).misses).toHaveLength(1)
    expect(withoutGone(gone, stock, NOW + 30 * DAY).misses).toHaveLength(0)
    expect(withoutGone(missed, stock, NOW + 99 * DAY).misses).toHaveLength(1)
  })
})

describe('what the server is asked for', () => {
  const missed = withAnswer(NOTHING_YET, judge, 4, NOW)
  const thing = { type: 'count', archetype: 'Crustle', card: 'Judge', otherCard: null }
  const full: Stock = { queue: [poffin, poffin, poffin, poffin, poffin, crustle], about: {} }

  it('is more once 5 questions are left, without those on hand or answered lately', () => {
    expect(askFor(full, NOTHING_YET, undefined, NOW)).toBeUndefined()
    const history = withAnswer(NOTHING_YET, switches, 2, NOW)
    const ask = askFor({ ...full, queue: full.queue.slice(1) }, history, judge, NOW)
    expect(ask).toMatchObject({ more: true, things: [], filter: {} })
    expect(new Set(ask!.skip)).toEqual(new Set([switches, judge, poffin, crustle].map(keyOf)))
  })

  it('has a thing as soon as it is missed, once', () => {
    expect(askFor(full, missed, undefined, NOW)).toMatchObject({ more: false, things: [thing] })
    expect(askFor({ ...full, about: stock.about }, missed, undefined, NOW)).toBeUndefined()
  })

  it('has a thing missed before only once it is due, and never one the deck kept to leaves out', () => {
    const later = withAnswer(answerNew(missed, 5), judgeAgain, 2, NOW)
    expect(askFor(full, later, undefined, NOW + DAY - 1)).toBeUndefined()
    expect(askFor(full, later, undefined, NOW + DAY)).toMatchObject({ things: [thing] })
    expect(
      askFor(full, { ...later, filter: { deck: 'Dragapult' } }, undefined, NOW + DAY),
    ).toBeUndefined()
  })

  it('has at most 10 things, those due the longest first', () => {
    let h = NOTHING_YET
    for (let i = 0; i < 12; i++) h = withAnswer(h, count('Crustle', `Card ${i}`, 'A-1'), 4, NOW + i)
    expect(askFor(full, h, undefined, NOW + DAY)!.things.map((t) => t.card)).toEqual(
      Array.from({ length: 10 }, (_, i) => `Card ${i}`),
    )
  })

  it('is added to what is there, or replaces it when there is a new set', () => {
    const ask = { filter: {}, more: true, things: [judge], skip: [] }
    const batch: EndlessBatch = {
      set: 1,
      decks: [],
      toAsk: [],
      source: { lists: 1, tournaments: 1, from: '2026-12-01', to: '2026-12-02' },
      questions: [poffin, crustle],
      about: [[judge]],
    }
    const one = withBatch(NO_STOCK, ask, batch)
    expect(one).toMatchObject({ queue: [poffin, crustle], info: { set: 1 } })
    const two = withBatch(
      one,
      { ...ask, things: [] },
      { ...batch, questions: [crustle, switches], about: [] },
    )
    expect(two.queue).toEqual([poffin, crustle, switches])
    expect(two.about).toEqual({ 'count|Crustle|Judge|': [judge] })
    const other = withBatch(
      two,
      { ...ask, things: [] },
      { ...batch, set: 2, questions: [switches], about: [] },
    )
    expect(other).toMatchObject({ queue: [switches], about: {}, info: { set: 2 } })
  })

  it('knows the decks one can keep to: those a question names', () => {
    expect(decksToAsk([judge, poffin, deck('Toucannon', 'A-9')])).toEqual(['Crustle', 'Dragapult'])
  })
})

describe('what is saved', () => {
  beforeEach(() => localStorage.clear())
  it('is read back, and is nothing before the first time or when it is broken', () => {
    expect(readEndless()).toBeUndefined()
    const h = withAnswer(NOTHING_YET, judge, 4, NOW)
    saveEndless(h)
    expect(readEndless()).toEqual(h)
    localStorage.setItem('porylabs.drill.endless', '{')
    expect(readEndless()).toBeUndefined()
  })
})
