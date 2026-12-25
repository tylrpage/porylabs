// What the Pages Functions share: the few D1 calls they make, JSON answers, and the hashed
// visitor for rate limits. No handlers here, so Pages makes no route of it.

/** The few D1 calls the functions make (the full types are @cloudflare/workers-types). */
export interface D1Database {
  prepare(sql: string): D1PreparedStatement
  batch(statements: D1PreparedStatement[]): Promise<D1Result[]>
}
export interface D1PreparedStatement {
  bind(...values: unknown[]): D1PreparedStatement
  first<T>(): Promise<T | null>
  all<T>(): Promise<{ results: T[] }>
  run(): Promise<D1Result>
}
export interface D1Result {
  meta: { last_row_id: number; changes: number }
  /** The rows, for a SELECT. */
  results?: unknown[]
}

export const json = (status: number, body: object, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json', ...headers },
  })

/** The SHA-256 of a string, as hex. */
export async function sha256Hex(text: string): Promise<string> {
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))
  return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, '0')).join('')
}

/** A visitor for the rate limits: a hash of their IP address, never the address. */
export const visitorOf = (request: Request): Promise<string> =>
  sha256Hex(request.headers.get('CF-Connecting-IP') ?? 'unknown')

/** Whether a visitor has made `limit` requests within the last `windowMs`, by the database's `sends`, which
 *  is first cleared of older ones. The caller adds this one. */
export async function isOverLimit(
  db: D1Database,
  visitor: string,
  now: number,
  { limit, windowMs }: { limit: number; windowMs: number },
): Promise<boolean> {
  await db
    .prepare('DELETE FROM sends WHERE at <= ?')
    .bind(now - windowMs)
    .run()
  const recent = await db
    .prepare('SELECT COUNT(*) AS n FROM sends WHERE visitor = ?')
    .bind(visitor)
    .first<{ n: number }>()
  return (recent?.n ?? 0) >= limit
}

/** The answer to a visitor over the limit. */
export const tooMany = (windowMs: number) =>
  json(429, { error: 'tooMany' }, { 'Retry-After': String(windowMs / 1000) })
