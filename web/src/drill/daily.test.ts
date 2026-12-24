import { describe, expect, it } from 'vitest'
import {
  type Daily,
  type DailyHistory,
  dayAfter,
  dayOf,
  daysInARow,
  shareText,
  untilMidnight,
  withAnswers,
} from './daily.ts'
import type { Drill } from './question.ts'

const count = (answers: number[]): Drill => ({
  type: 'count',
  archetype: 'Dragapult',
  card: 'Ultra Ball',
  otherCard: null,
  difficulty: 'very hard',
  question: { cards: [], answers, why: '' },
})
const daily: Daily = { day: '2026-12-24', questions: [count([3]), count([1, 2]), count([4])] }

describe('the day of a daily', () => {
  it('is the date where the player is, until their midnight', () => {
    expect(dayOf(new Date(2026, 11, 24, 23, 59).getTime())).toBe('2026-12-24')
    expect(dayOf(new Date(2026, 11, 25, 0, 0).getTime())).toBe('2026-12-25')
  })

  it('goes on over the end of a month and a year', () => {
    expect(dayAfter('2026-12-31')).toBe('2027-01-01')
    expect(dayAfter('2027-03-01', -1)).toBe('2027-02-28')
  })

  it('says the wait for the next', () => {
    const at = (h: number, m: number) => untilMidnight(new Date(2026, 11, 24, h, m).getTime())
    expect([at(18, 48), at(23, 0), at(23, 59)]).toEqual(['5 h 12 min', '1 h 0 min', '1 min'])
  })
})

describe('the result to share', () => {
  it('has the date, a square for each question and the score, and nothing of the questions', () => {
    expect(shareText(daily, [3, 0, 4])).toBe(
      'porylabs daily drill, Dec 24\n🟩🟥🟩 2/3\nporylabs.com/decklist-drilling',
    )
  })
})

describe('days in a row', () => {
  const finished = (...days: string[]): DailyHistory => ({
    finished: Object.fromEntries(days.map((d) => [d, { right: 0, of: 3 }])),
  })

  it('count every day finished, whatever the score', () => {
    expect(daysInARow(finished('2026-12-22', '2026-12-23', '2026-12-24'), '2026-12-24')).toBe(3)
  })

  it("last through today until today's is finished, and end with a day missed", () => {
    expect(daysInARow(finished('2026-12-22', '2026-12-23'), '2026-12-24')).toBe(2)
    expect(daysInARow(finished('2026-12-21', '2026-12-22'), '2026-12-24')).toBe(0)
    expect(daysInARow(finished('2026-12-22', '2026-12-24'), '2026-12-24')).toBe(1)
  })

  it('take only a daily answered to the end', () => {
    const half = withAnswers({ finished: {} }, daily, [3, 1])
    expect(half).toEqual({ current: { day: '2026-12-24', answers: [3, 1] }, finished: {} })
    expect(withAnswers(half, daily, [3, 1, 0]).finished).toEqual({
      '2026-12-24': { right: 2, of: 3 },
    })
  })
})
