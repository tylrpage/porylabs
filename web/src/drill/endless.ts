// Endless: one drill question after another (docs/decklist-drilling.md, "The score" and "Missed answers come
// back"). What it keeps is in this browser only: the totals, the streak, and the things missed. The questions
// come from the server a few at a time (functions/api/drill/endless.ts).

import { dayOf } from './daily.ts'
import { type Answer, type Difficulty, type Drill, isRight, type Thing } from './question.ts'
import type { Source } from './source.ts'

/** With a deck, its difficulty isn't used: only questions that name the deck are asked. */
export interface Filter {
  deck?: string
  difficulty?: Difficulty
}

/** What the page asks the server for. */
export interface EndlessAsk {
  filter: Filter
  /** Whether new questions are wanted, or only those about the things. */
  more: boolean
  /** Things missed, to get every question about. */
  things: Thing[]
  /** Questions not to send as new ones, by `keyOf`, unless there are no others. */
  skip: string[]
}

/** What the server says of the set its questions are from. */
export interface SetInfo {
  /** Its number: another once there is a new set. */
  set: number
  /** Every archetype that can be picked where a question has no choices, by name. */
  decks: string[]
  /** The decks one can keep to. */
  toAsk: string[]
  source: Source
}

export interface EndlessBatch extends SetInfo {
  /** New ones, in the order to ask them. Empty when the set has none for the filter. */
  questions: Drill[]
  /** The questions about each thing asked for, in the same order. */
  about: Drill[][]
}

/** The questions the page has from the server, all from one set. */
export interface Stock {
  info?: SetInfo
  /** New ones not asked yet. */
  queue: Drill[]
  /** Those about each thing missed that was looked up, by `thingKey`. */
  about: Record<string, Drill[]>
}

export const NO_STOCK: Stock = { queue: [], about: {} }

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
/** With this many new questions left or fewer, more are fetched. */
const LOW = 5
/** Things looked up at once. The server takes no more. */
const THINGS = 10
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
export const decksToAsk = (questions: Drill[]): string[] =>
  [...new Set(questions.filter((q) => !asksWhichDeck(q)).map((q) => q.archetype))].sort()

const dueAt = (miss: Miss) => miss.asked + GAPS[miss.gap] * DAY
const isDue = (miss: Miss, answered: number, now: number) =>
  miss.gap === 0 ? answered - miss.answered >= FIRST_GAP : now >= dueAt(miss)

/** What to ask the server for now: more new questions when few are left, and those about things missed that
 *  are due, or will be within a few questions. `open` is the question being asked. Undefined when there is
 *  enough of both. */
export function askFor(
  { queue, about }: Stock,
  { misses, answered, recent, filter }: EndlessHistory,
  open: Drill | undefined,
  now: number,
): EndlessAsk | undefined {
  const things = misses
    .filter((m) => (m.gap === 0 || isDue(m, answered, now)) && !about[thingKey(m.thing)])
    // With a deck, one that never fits isn't looked up.
    .filter(
      ({ thing }) =>
        filter.deck === undefined || (thing.archetype === filter.deck && !asksWhichDeck(thing)),
    )
    .sort((a, b) => dueAt(a) - dueAt(b))
    .slice(0, THINGS)
    .map((m) => m.thing)
  const more = queue.length <= LOW
  if (!more && !things.length) return undefined
  return {
    filter,
    more,
    things,
    skip: [...recent, ...[...(open ? [open] : []), ...queue].map(keyOf)],
  }
}

/** The stock with what the server answered. Another set's questions replace all there were. */
export function withBatch(
  stock: Stock,
  { things }: EndlessAsk,
  { questions, about, ...info }: EndlessBatch,
): Stock {
  const from = stock.info?.set === info.set ? stock : NO_STOCK
  const queued = new Set(from.queue.map(keyOf))
  return {
    info,
    queue: [...from.queue, ...questions.filter((q) => !queued.has(keyOf(q)))],
    about: {
      ...from.about,
      ...Object.fromEntries(things.map((t, i) => [thingKey(t), about[i] ?? []])),
    },
  }
}

/** A question about the thing that has been due the longest, with other cards than lately, if one is due.
 *  `sinceRepeat` is how many new ones were asked since the last that came back. */
export function dueQuestion(
  stock: Stock,
  { misses, answered, recent, filter }: EndlessHistory,
  sinceRepeat: number,
  now: number,
): Drill | undefined {
  if (sinceRepeat < NEW_BETWEEN) return undefined
  const due = misses.filter((m) => isDue(m, answered, now)).sort((a, b) => dueAt(a) - dueAt(b))
  for (const { thing } of due) {
    const about = (stock.about[thingKey(thing)] ?? []).filter((q) => matches(q, filter))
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

/** Without the things looked up that today's set has nothing about, and had nothing about for long. */
export const withoutGone = (
  history: EndlessHistory,
  { about }: Stock,
  now: number,
): EndlessHistory => ({
  ...history,
  misses: history.misses.filter(
    (m) => about[thingKey(m.thing)]?.length !== 0 || now < dueAt(m) + WAITS * DAY,
  ),
})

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
