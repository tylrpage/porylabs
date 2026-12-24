// Endless: one drill question after another (docs/decklist-drilling.md, "The score" and "Missed answers come
// back"). What it keeps is in this browser only: the totals, the streak, and the things missed.

import { dayOf } from './daily.ts'
import { type Answer, type Difficulty, type Drill, isRight, type Thing } from './question.ts'
import type { Source } from './source.ts'

/** What the page reads of the set `npm run drill-set` writes, while developing. */
export interface EndlessFile {
  decks: string[]
  source: Source
  questions: Drill[]
  /** Mixed batches: each is places in `questions`, in the order to ask them. */
  batches: number[][]
}

/** With a deck, its difficulty isn't used: only questions that name the deck are asked. */
export interface Filter {
  deck?: string
  difficulty?: Difficulty
}

/** A thing missed, which comes back until it is learned. */
export interface Miss {
  thing: Thing
  /** Its place in `GAPS`. */
  gap: number
  /** When it was last asked, and how many questions had been answered in endless by then. */
  asked: number
  answered: number
  /** The right answers then. */
  answers: Answer[]
}

export interface EndlessHistory {
  right: number
  answered: number
  /** Right answers in a row. */
  streak: number
  /** The totals of each day. Not shown. */
  days: Record<string, { right: number; answered: number }>
  misses: Miss[]
  /** The questions answered last, the newest at the end, by `keyOf`. */
  recent: string[]
  filter: Filter
}

export const NOTHING_YET: EndlessHistory = {
  right: 0,
  answered: 0,
  streak: 0,
  days: {},
  misses: [],
  recent: [],
  filter: {},
}

/** The first gap is in questions, the rest in days. */
const FIRST_GAP = 5
const GAPS = [0, 1, 3, 7, 21]
/** A thing nothing can be asked about is dropped this many days after it was due. */
const WAITS = 30
const RECENT = 200
/** At least this many new questions between two that come back. */
const NEW_BETWEEN = 2
const DAY = 864e5

const thingKey = ({ type, archetype, card, otherCard }: Thing) =>
  [type, archetype, card, otherCard].join('|')

/** What it is about and the cards shown, as a short text: 200 are kept. */
export function keyOf(drill: Drill): string {
  const text = `${thingKey(drill)}|${drill.question.cards.map((c) => c.print).join()}`
  let hash = 0
  for (let i = 0; i < text.length; i++) hash = (Math.imul(hash, 31) + text.charCodeAt(i)) | 0
  return (hash >>> 0).toString(36)
}

const asksWhichDeck = ({ type }: Thing) => type === 'archetype' || type === 'mulligan'

export function matches(drill: Drill, { deck, difficulty }: Filter): boolean {
  if (deck !== undefined) return drill.archetype === deck && !asksWhichDeck(drill)
  return difficulty === undefined || drill.difficulty === difficulty
}

/** The decks one can keep to: those with a question that names them. */
export const decksToAsk = ({ questions }: EndlessFile): string[] =>
  [...new Set(questions.filter((q) => !asksWhichDeck(q)).map((q) => q.archetype))].sort()

function shuffled<T>(items: T[], random: () => number): T[] {
  const left = [...items]
  for (let i = left.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1))
    ;[left[i], left[j]] = [left[j], left[i]]
  }
  return left
}

/** New questions to ask next, in order. Those answered lately only when there are no others. Empty when
 *  nothing matches. */
export function newQuestions(
  { questions, batches }: EndlessFile,
  filter: Filter,
  recent: string[],
  random: () => number,
): Drill[] {
  const isRecent = new Set(recent)
  const fresh = (drills: Drill[]) => drills.filter((q) => !isRecent.has(keyOf(q)))
  if (filter.deck !== undefined) {
    const all = questions.filter((q) => matches(q, filter))
    const unseen = fresh(all)
    // One about each thing, or what has the most questions would come up the most.
    const things = new Map(
      shuffled(unseen.length ? unseen : all, random).map((q) => [thingKey(q), q]),
    )
    return shuffled([...things.values()], random)
  }
  // From the batches, which have each deck as often as it is played.
  let first: Drill[] = []
  for (const batch of shuffled(batches, random)) {
    const all = batch.map((place) => questions[place]).filter((q) => matches(q, filter))
    const unseen = fresh(all)
    if (unseen.length) return unseen
    if (!first.length) first = all
  }
  return first
}

const isDue = (miss: Miss, answered: number, now: number) =>
  miss.gap === 0 ? answered - miss.answered >= FIRST_GAP : now >= miss.asked + GAPS[miss.gap] * DAY

/** A question about the thing that has been due the longest, with other cards than lately, if one is due.
 *  `sinceRepeat` is how many new ones were asked since the last that came back. */
export function dueQuestion(
  { questions }: EndlessFile,
  { misses, answered, recent, filter }: EndlessHistory,
  sinceRepeat: number,
  now: number,
): Drill | undefined {
  if (sinceRepeat < NEW_BETWEEN) return undefined
  const due = misses
    .filter((m) => isDue(m, answered, now))
    .sort((a, b) => a.asked + GAPS[a.gap] * DAY - (b.asked + GAPS[b.gap] * DAY))
  for (const { thing } of due) {
    const key = thingKey(thing)
    const about = questions.filter((q) => thingKey(q) === key && matches(q, filter))
    // -1 for one not answered lately, so it goes first; then the one longest ago.
    const lately = new Map(about.map((q) => [q, recent.lastIndexOf(keyOf(q))]))
    about.sort((a, b) => lately.get(a)! - lately.get(b)!)
    if (about.length) return about[0]
  }
  return undefined
}

/** The things missed once this was answered: right moves one that was due to its next gap, and past the last
 *  it is learned. Wrong starts it over. */
function withThing(history: EndlessHistory, drill: Drill, right: boolean, now: number): Miss[] {
  const { type, archetype, card, otherCard } = drill
  const thing = { type, archetype, card, otherCard }
  const key = thingKey(thing)
  const before = history.misses.find((m) => thingKey(m.thing) === key)
  if (right && (!before || !isDue(before, history.answered, now))) return history.misses
  const others = history.misses.filter((m) => m !== before)
  // What was right when it was missed no longer is: the gaps start over with the new answer.
  const answers = drill.question.answers as Answer[]
  const hasChanged = !!before && !before.answers.some((a) => answers.includes(a))
  const gap = right ? (hasChanged ? 0 : before!.gap) + 1 : 0
  if (gap === GAPS.length) return others
  return [...others, { thing, gap, asked: now, answered: history.answered, answers }]
}

/** The history once this answer is given. */
export function withAnswer(
  history: EndlessHistory,
  drill: Drill,
  answer: Answer,
  now: number,
): EndlessHistory {
  const right = isRight(drill, answer)
  const one = right ? 1 : 0
  const day = dayOf(now)
  const today = history.days[day] ?? { right: 0, answered: 0 }
  return {
    ...history,
    right: history.right + one,
    answered: history.answered + 1,
    streak: right ? history.streak + 1 : 0,
    days: { ...history.days, [day]: { right: today.right + one, answered: today.answered + 1 } },
    misses: withThing(history, drill, right, now),
    recent: [...history.recent, keyOf(drill)].slice(-RECENT),
  }
}

/** A daily's misses come back in endless, but its answers don't count there. */
export const withDailyAnswer = (
  history: EndlessHistory,
  drill: Drill,
  answer: Answer,
  now: number,
): EndlessHistory =>
  isRight(drill, answer) ? history : { ...history, misses: withThing(history, drill, false, now) }

/** Without the things today's set has had nothing about for long. */
export function withoutGone(
  history: EndlessHistory,
  { questions }: EndlessFile,
  now: number,
): EndlessHistory {
  const things = new Set(questions.map(thingKey))
  const misses = history.misses.filter(
    (m) => things.has(thingKey(m.thing)) || now < m.asked + (GAPS[m.gap] + WAITS) * DAY,
  )
  return { ...history, misses }
}

const KEY = 'porylabs.drill.endless'

/** Undefined when nothing is saved, or nothing can be (a private window). */
export function readEndless(): EndlessHistory | undefined {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? 'null') as EndlessHistory | null
    return saved?.misses ? { ...NOTHING_YET, ...saved } : undefined
  } catch {
    return undefined
  }
}

/** Without storage the page still works, and forgets. */
export function saveEndless(history: EndlessHistory): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(history))
  } catch {
    // Nothing to do.
  }
}

export const forgetEndless = (): void => localStorage.removeItem(KEY)
