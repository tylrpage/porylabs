// POST /api/drill/endless: the next questions of endless (docs/decklist-drilling.md, "The server"). The body is
// an EndlessAsk: up to 20 new questions for a filter, and every question about each of a few things
// missed, for the page to bring back with other cards shown. Nothing asked is kept.
//
// Refused: a body over MAX_ASK_BYTES (413), anything but an EndlessAsk (400), and a visitor's request past
// the rate limit (429).

import type { EndlessAsk, Filter } from '../../../src/drill/endless.ts'
import type { Thing } from '../../../src/drill/question.ts'
import { type DrillEnv, limited, refuse, send } from '../../_lib/drill.ts'
import type { D1Database } from '../../_lib/server.ts'

export const MAX_ASK_BYTES = 20_000
/** New questions in one answer. */
export const BATCH = 20
export const MAX_THINGS = 10
const MAX_SKIP = 300
/** Mixed batches looked through for one with something not asked lately, */
const LOOKED_AT = 5
/** and for questions of one difficulty, of which each has a few. */
const LOOKED_AT_FOR_ONE = 10

const isObject = (x: unknown): x is Record<string, unknown> =>
  typeof x === 'object' && x !== null && !Array.isArray(x)
const isName = (x: unknown): x is string => typeof x === 'string' && x.length <= 100
const isNameOr = (x: unknown, none: null | undefined) => x === none || isName(x)

/** The body as an EndlessAsk, or null. */
function askOf(text: string): EndlessAsk | null {
  let ask: unknown
  try {
    ask = JSON.parse(text)
  } catch {
    return null
  }
  if (!isObject(ask)) return null
  const { filter, more, things, skip } = ask
  const isAsk =
    typeof more === 'boolean' &&
    isObject(filter) &&
    isNameOr(filter.deck, undefined) &&
    isNameOr(filter.difficulty, undefined) &&
    Array.isArray(skip) &&
    skip.length <= MAX_SKIP &&
    skip.every(isName) &&
    Array.isArray(things) &&
    things.length <= MAX_THINGS &&
    things.every(
      (t) =>
        isObject(t) &&
        isName(t.type) &&
        isName(t.archetype) &&
        isNameOr(t.card, null) &&
        isNameOr(t.otherCard, null),
    )
  return isAsk ? (ask as unknown as EndlessAsk) : null
}

function shuffled<T>(items: T[], random: () => number): T[] {
  const left = [...items]
  for (let i = left.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1))
    ;[left[i], left[j]] = [left[j], left[i]]
  }
  return left
}

// D1's free plan reads 5 million rows a day, and a set has about 6,000 questions. Left to itself SQLite reads
// them all for most of these, so the queries name the index, and CROSS JOIN keeps the order of the tables.

interface SetRow {
  id: number
  decks: string
  to_ask: string
  source: string
  batches: number
}
interface Found {
  place: number
  seen_key: string
}

/** The places of new questions about one deck that name it, one for each thing, or what has the most
 *  questions would come up the most. Those asked lately only when there are no others. */
async function aboutDeck(
  db: D1Database,
  set: SetRow,
  deck: string,
  skip: Set<string>,
  random: () => number,
): Promise<number[]> {
  const { results } = await db
    .prepare(
      "SELECT place, seen_key, type, card, other_card FROM questions INDEXED BY questions_by_thing WHERE set_id = ? AND archetype = ? AND type NOT IN ('archetype', 'mulligan')",
    )
    .bind(set.id, deck)
    .all<Found & { type: string; card: string; other_card: string }>()
  const unseen = results.filter((q) => !skip.has(q.seen_key))
  const things = new Map(
    shuffled(unseen.length ? unseen : results, random).map((q) => [
      [q.type, q.card, q.other_card].join('|'),
      q.place,
    ]),
  )
  return shuffled([...things.values()], random)
}

/** The places of new questions from the mixed batches, which have each deck as often as it is played: one
 *  batch in its order, or what several have of one difficulty. */
async function mixed(
  db: D1Database,
  set: SetRow,
  difficulty: string | undefined,
  skip: Set<string>,
  random: () => number,
): Promise<number[]> {
  const all = Array.from({ length: set.batches }, (_, n) => n)
  const some = shuffled(all, random).slice(0, difficulty ? LOOKED_AT_FOR_ONE : LOOKED_AT)
  const { results } = await db
    .prepare(
      'SELECT b.n, q.place, q.seen_key, q.difficulty FROM batches b CROSS JOIN json_each(b.places) j ' +
        'CROSS JOIN questions q WHERE q.set_id = b.set_id AND q.place = j.value AND b.set_id = ? AND b.n IN (SELECT value FROM json_each(?)) ORDER BY b.n, j.key',
    )
    .bind(set.id, JSON.stringify(some))
    .all<Found & { n: number; difficulty: string }>()
  const unseen = results.filter((q) => !skip.has(q.seen_key))
  if (difficulty) {
    const ofIt = (rows: typeof results) => [
      ...new Set(rows.filter((q) => q.difficulty === difficulty).map((q) => q.place)),
    ]
    const fresh = ofIt(unseen)
    return shuffled(fresh.length ? fresh : ofIt(results), random)
  }
  const from = unseen.length ? unseen : results
  const n = some.find((batch) => from.some((q) => q.n === batch))
  return from.filter((q) => q.n === n).map((q) => q.place)
}

const newPlaces = (
  db: D1Database,
  set: SetRow,
  { deck, difficulty }: Filter,
  skip: Set<string>,
  random: () => number,
) =>
  deck === undefined
    ? mixed(db, set, difficulty, skip, random)
    : aboutDeck(db, set, deck, skip, random)

/** The questions at these places, as JSON, in this order. */
async function bodiesAt(db: D1Database, set: SetRow, places: number[]): Promise<string[]> {
  if (!places.length) return []
  const { results } = await db
    .prepare(
      'SELECT place, body FROM questions WHERE set_id = ? AND place IN (SELECT value FROM json_each(?))',
    )
    .bind(set.id, JSON.stringify(places))
    .all<{ place: number; body: string }>()
  const bodies = new Map(results.map((q) => [q.place, q.body]))
  return places.flatMap((p) => bodies.get(p) ?? [])
}

/** For each thing, every question about it, as JSON. */
async function bodiesAbout(db: D1Database, set: SetRow, things: Thing[]): Promise<string[][]> {
  if (!things.length) return []
  const about = await db.batch(
    things.map((t) =>
      db
        .prepare(
          'SELECT body FROM questions INDEXED BY questions_by_thing WHERE set_id = ? AND archetype = ? AND type = ? AND card = ? AND other_card = ?',
        )
        .bind(set.id, t.archetype, t.type, t.card ?? '', t.otherCard ?? ''),
    ),
  )
  return about.map(({ results }) => (results as { body: string }[]).map((q) => q.body))
}

const listOf = (bodies: string[]) => `[${bodies.join()}]`

/** The handler, with the clock and the dice passed in for tests. */
export async function handleEndless(
  { request, env }: { request: Request; env: DrillEnv },
  now: number,
  random: () => number,
): Promise<Response> {
  if (Number(request.headers.get('Content-Length')) > MAX_ASK_BYTES) return refuse(413, 'tooBig')
  const bytes = await request.arrayBuffer()
  if (bytes.byteLength > MAX_ASK_BYTES) return refuse(413, 'tooBig')
  const ask = askOf(new TextDecoder().decode(bytes))
  if (!ask) return refuse(400, 'notAnAsk')

  const db = env.DRILLS
  const over = await limited(request, db, now)
  if (over) return over
  const set = await db
    .prepare('SELECT id, decks, to_ask, source, batches FROM sets ORDER BY id DESC LIMIT 1')
    .first<SetRow>()
  if (!set) return refuse(503, 'noSet')
  const places = ask.more
    ? (await newPlaces(db, set, ask.filter, new Set(ask.skip), random)).slice(0, BATCH)
    : []
  const [questions, about] = await Promise.all([
    bodiesAt(db, set, places),
    bodiesAbout(db, set, ask.things),
  ])
  // Put together as text: the free plan has 10 ms of CPU for a request.
  return send(
    `{"set":${set.id},"decks":${set.decks},"toAsk":${set.to_ask},"source":${set.source},` +
      `"questions":${listOf(questions)},"about":${listOf(about.map(listOf))}}`,
  )
}

export const onRequestPost = (context: { request: Request; env: DrillEnv }) =>
  handleEndless(context, Date.now(), Math.random)
