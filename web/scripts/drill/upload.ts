// The drill questions as rows of the drills database (docs/decklist-drilling.md, "The server"): the SQL that
// puts a new set and new dailies there. How a question was made, and the dailies' samples, aren't in it.

import type { ServedDaily } from '../../src/drill/daily.ts'
import { decksToAsk, keyOf } from '../../src/drill/endless.ts'
import type { Drill } from '../../src/drill/question.ts'
import { type Lesson, NO_REPEAT_DAYS } from './daily.ts'
import type { DrillSet } from './set.ts'

export interface Upload {
  /** Above every set's before it: the time it was written. */
  id: number
  set: DrillSet
  dailies: { daily: ServedDaily; lessons: Lesson[] }[]
}

const quoted = (text: string) => `'${text.replaceAll("'", "''")}'`
const jsonOf = (value: unknown) => quoted(JSON.stringify(value))

/** What the page gets of a question. Fields are named one by one, so how it was made stays here. */
const bodyOf = ({ type, archetype, card, otherCard, difficulty, question }: Drill): Drill => ({
  type,
  archetype,
  card,
  otherCard,
  difficulty,
  question,
})

/**
 * The statements, in order. The new set is served once its row in `sets` is there, after all its questions,
 * so an upload that stops midway leaves the last set served. A daily already handed out somewhere in the
 * world stays as it is, by the database's own clock.
 */
export function uploadStatements({ id, set, dailies }: Upload): string[] {
  const newest = '(SELECT id FROM sets ORDER BY id DESC LIMIT 2)'
  return [
    ...set.questions.map(
      (q, place) =>
        `INSERT INTO questions (set_id, place, type, archetype, card, other_card, difficulty, seen_key, body) VALUES (${id}, ${place}, ` +
        `${[q.type, q.archetype, q.card ?? '', q.otherCard ?? '', q.difficulty, keyOf(q)].map(quoted).join(', ')}, ${jsonOf(bodyOf(q))})`,
    ),
    ...set.batches.map(
      (places, n) =>
        `INSERT INTO batches (set_id, n, places) VALUES (${id}, ${n}, ${jsonOf(places)})`,
    ),
    `INSERT INTO sets (id, day, decks, to_ask, source, batches) VALUES (${id}, ${quoted(set.day)}, ` +
      `${jsonOf(set.decks)}, ${jsonOf(decksToAsk(set.questions))}, ${jsonOf(set.source)}, ${set.batches.length})`,
    ...dailies.map(
      ({ daily, lessons }) =>
        `INSERT INTO dailies (day, body, lessons) VALUES (${quoted(daily.day)}, ` +
        `${jsonOf({ ...daily, questions: daily.questions.map(bodyOf) })}, ${jsonOf(lessons)}) ` +
        'ON CONFLICT (day) DO UPDATE SET body = excluded.body, lessons = excluded.lessons ' +
        "WHERE excluded.day > date('now', '+14 hours')",
    ),
    `DELETE FROM questions WHERE set_id NOT IN ${newest}`,
    `DELETE FROM batches WHERE set_id NOT IN ${newest}`,
    `DELETE FROM sets WHERE id NOT IN ${newest}`,
    // What the next dailies must not repeat is read from those of the last two weeks.
    `DELETE FROM dailies WHERE day < date('now', '-12 hours', '-${NO_REPEAT_DAYS} days')`,
  ]
}
