// What the drill endpoints share (docs/decklist-drilling.md, "The server"): the rate limit, and which
// dailies may be sent. `npm run drill-upload` uses the dates too. No handlers here, so Pages makes no route of it.

import { type D1Database, isOverLimit, json, tooMany, visitorOf } from './server.ts'

export interface DrillEnv {
  DRILLS: D1Database
}

/** Requests one visitor can make in a window. Endless makes one for each batch of 20, and one for a miss. */
export const RATE_LIMIT = 40
export const RATE_WINDOW_MS = 60_000

const dateIn = (hours: number, now: number) =>
  new Date(now + hours * 3_600_000).toISOString().slice(0, 10)

/** The latest date it is anywhere: clocks run up to 14 hours ahead of UTC. No later daily is handed out. */
export const lastDate = (now: number): string => dateIn(14, now)
/** The earliest date it is anywhere: up to 12 hours behind. No earlier daily can be played. */
export const firstDate = (now: number): string => dateIn(-12, now)

/** Questions are kept by neither browsers nor search engines. */
const HEADERS = { 'Cache-Control': 'no-store', 'X-Robots-Tag': 'noindex' }

export const refuse = (status: number, error: string) => json(status, { error }, HEADERS)

/** An answer already written as JSON. */
export const send = (body: string) =>
  new Response(body, { headers: { 'Content-Type': 'application/json', ...HEADERS } })

/** Counts this request, or answers it when the visitor has made too many. */
export async function limited(
  request: Request,
  db: D1Database,
  now: number,
): Promise<Response | undefined> {
  const visitor = await visitorOf(request)
  if (await isOverLimit(db, visitor, now, { limit: RATE_LIMIT, windowMs: RATE_WINDOW_MS }))
    return tooMany(RATE_WINDOW_MS)
  await db.prepare('INSERT INTO sends (visitor, at) VALUES (?, ?)').bind(visitor, now).run()
  return undefined
}
