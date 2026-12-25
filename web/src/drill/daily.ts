// The daily: the same few drill questions for everyone, one set for each date (docs/decklist-drilling.md,
// "The daily"). What the page keeps of it, in this browser only: today's answers, and the score of every day finished.

import { type Answer, type Drill, isRight } from './question.ts'
import type { Source } from './source.ts'

export interface Daily {
  /** YYYY-MM-DD. A player gets the one of their own date. */
  day: string
  questions: Drill[]
}

/** A daily as the server sends it. */
export interface ServedDaily extends Daily {
  /** Every archetype that can be picked where a question has no choices, by name, when it was written. */
  decks: string[]
  source: Source
}

/** What `npm run drill-dailies` and `npm run drill-upload` write, for the dev server only. */
export interface DailyFile {
  dailies: ServedDaily[]
  /** `decks` and `source` are the samples'. */
  decks: string[]
  /** The decks that can be asked about, the most played first, all Dragapult builds as one. */
  ranks: string[]
  source: Source
  /** One question about every deck for each place in the daily, in the order of `ranks`: to judge how
   *  hard a place is with a niche deck in it. */
  samples: { name: string; questions: Drill[] }[]
}

/** The date where the player is. */
export function dayOf(time: number): string {
  const d = new Date(time)
  const two = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`
}

/** Noon, so no change of clocks moves it to another date. */
const noonOf = (day: string) => new Date(`${day}T12:00:00`)

export function dayAfter(day: string, days = 1): string {
  const d = noonOf(day)
  d.setDate(d.getDate() + days)
  return dayOf(d.getTime())
}

/** "5 h 12 min" to the player's next midnight. */
export function untilMidnight(now: number): string {
  const d = new Date(now)
  const midnight = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1).getTime()
  const minutes = Math.ceil((midnight - now) / 60_000)
  const hours = Math.floor(minutes / 60)
  return hours ? `${hours} h ${minutes % 60} min` : `${minutes} min`
}

export interface Score {
  right: number
  of: number
}

export function scoreOf(questions: Drill[], answers: Answer[]): Score {
  return {
    right: questions.filter((q, i) => i < answers.length && isRight(q, answers[i])).length,
    of: questions.length,
  }
}

/** The result to paste elsewhere, with nothing of the questions in it. */
export function shareText({ day, questions }: Daily, answers: Answer[]): string {
  const { right, of } = scoreOf(questions, answers)
  const date = noonOf(day).toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
  const squares = questions.map((q, i) => (isRight(q, answers[i]) ? '🟩' : '🟥')).join('')
  return `porylabs daily drill, ${date}\n${squares} ${right}/${of}\nporylabs.com/decklist-drilling`
}

export interface DailyHistory {
  /** The daily answered last, and its answers so far, in order. */
  current?: { day: string; answers: Answer[] }
  /** The score of each day finished. */
  finished: Record<string, Score>
}

const KEY = 'porylabs.drill.daily'

export function readHistory(): DailyHistory {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? 'null') as DailyHistory | null
    return saved?.finished ? saved : { finished: {} }
  } catch {
    return { finished: {} }
  }
}

/** Without storage (a private window) the page still works, and forgets. */
export function saveHistory(history: DailyHistory): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(history))
  } catch {
    // Nothing to do.
  }
}

export const forgetHistory = (): void => localStorage.removeItem(KEY)

/** The history once these are the answers given to a daily. Its day is the one it was started on, even past midnight. */
export function withAnswers(
  history: DailyHistory,
  { day, questions }: Daily,
  answers: Answer[],
): DailyHistory {
  return {
    current: { day, answers },
    finished:
      answers.length < questions.length
        ? history.finished
        : { ...history.finished, [day]: scoreOf(questions, answers) },
  }
}

/** Days finished in a row, whatever the scores, up to today, or to yesterday while today's isn't finished. */
export function daysInARow({ finished }: DailyHistory, today: string): number {
  let day = finished[today] ? today : dayAfter(today, -1)
  let days = 0
  for (; finished[day]; day = dayAfter(day, -1)) days++
  return days
}
