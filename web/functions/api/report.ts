// POST /api/report: a report sent from the Report dialog, stored in the reports database
// (docs/replay-viewer.md, "Report (M6.3)"). A Cloudflare Pages Function, deployed with the site;
// the database is bound as REPORTS in wrangler.toml, its tables are in migrations/.
//
// Refused: a body over MAX_REPORT_BYTES (413), anything but a porylabs report (400), and a
// visitor's send past RATE_LIMIT within RATE_WINDOW_MS (429). A visitor is a hash of their IP
// address, kept only in `sends` and only for the window; the report itself is stored as sent.

/** The few D1 calls this function makes (the full types are @cloudflare/workers-types). */
export interface D1Database {
  prepare(sql: string): D1PreparedStatement
  batch(statements: D1PreparedStatement[]): Promise<D1Result[]>
}
interface D1PreparedStatement {
  bind(...values: unknown[]): D1PreparedStatement
  first<T>(): Promise<T | null>
  run(): Promise<D1Result>
}
interface D1Result {
  meta: { last_row_id: number }
}

export interface Env {
  REPORTS: D1Database
}

/** About 1 MB: a long import with every goal's line is well under it. */
export const MAX_REPORT_BYTES = 1_000_000
/** Reports one visitor can send in a window. */
export const RATE_LIMIT = 3
export const RATE_WINDOW_MS = 60_000

/** Must match REPORT_FORMAT in src/replay/report.ts (not imported: it would bundle the app). */
const REPORT_FORMAT = 'porylabs-report'
/** Pages still open from before the rename to porylabs send this. */
const LEGACY_REPORT_FORMAT = 'porytools-report'

const json = (status: number, body: object, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json', ...headers },
  })

const tooBig = () => json(413, { error: 'tooBig' })

async function visitorOf(request: Request): Promise<string> {
  const ip = request.headers.get('CF-Connecting-IP') ?? 'unknown'
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(ip))
  return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, '0')).join('')
}

function isReport(text: string): boolean {
  try {
    const value: unknown = JSON.parse(text)
    return (
      typeof value === 'object' &&
      value !== null &&
      [REPORT_FORMAT, LEGACY_REPORT_FORMAT].includes(
        (value as { format?: unknown }).format as string,
      )
    )
  } catch {
    return false
  }
}

/** The handler, with the clock passed in for tests. */
export async function handleReport(
  { request, env }: { request: Request; env: Env },
  now: number,
): Promise<Response> {
  const declared = Number(request.headers.get('Content-Length'))
  if (declared > MAX_REPORT_BYTES) return tooBig()
  const bytes = await request.arrayBuffer()
  if (bytes.byteLength > MAX_REPORT_BYTES) return tooBig()
  const text = new TextDecoder().decode(bytes)
  if (!isReport(text)) return json(400, { error: 'notAReport' })

  const db = env.REPORTS
  const visitor = await visitorOf(request)
  await db
    .prepare('DELETE FROM sends WHERE at <= ?')
    .bind(now - RATE_WINDOW_MS)
    .run()
  const recent = await db
    .prepare('SELECT COUNT(*) AS n FROM sends WHERE visitor = ?')
    .bind(visitor)
    .first<{ n: number }>()
  if ((recent?.n ?? 0) >= RATE_LIMIT) {
    return json(429, { error: 'tooMany' }, { 'Retry-After': String(RATE_WINDOW_MS / 1000) })
  }
  const [, stored] = await db.batch([
    db.prepare('INSERT INTO sends (visitor, at) VALUES (?, ?)').bind(visitor, now),
    db
      .prepare('INSERT INTO reports (received, report) VALUES (?, ?)')
      .bind(new Date(now).toISOString(), text),
  ])
  return json(201, { id: stored.meta.last_row_id })
}

export const onRequestPost = (context: { request: Request; env: Env }) =>
  handleReport(context, Date.now())
