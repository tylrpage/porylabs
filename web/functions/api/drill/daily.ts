// GET /api/drill/daily?day=YYYY-MM-DD: the daily of the player's own date (docs/decklist-drilling.md, "The
// server"). Only a date that it is somewhere in the world right now: any other gets the same 404 as one
// with no daily, so nothing says what is coming.

import { type DrillEnv, firstDate, lastDate, limited, refuse, send } from '../../_lib/drill.ts'

const DAY = /^\d{4}-\d{2}-\d{2}$/

/** The handler, with the clock passed in for tests. */
export async function handleDaily(
  { request, env }: { request: Request; env: DrillEnv },
  now: number,
): Promise<Response> {
  const day = new URL(request.url).searchParams.get('day') ?? ''
  if (!DAY.test(day)) return refuse(400, 'notADay')
  if (day < firstDate(now) || day > lastDate(now)) return refuse(404, 'noDaily')
  const db = env.DRILLS
  const over = await limited(request, db, now)
  if (over) return over
  const row = await db
    .prepare('SELECT body FROM dailies WHERE day = ?')
    .bind(day)
    .first<{ body: string }>()
  return row ? send(row.body) : refuse(404, 'noDaily')
}

export const onRequestGet = (context: { request: Request; env: DrillEnv }) =>
  handleDaily(context, Date.now())
