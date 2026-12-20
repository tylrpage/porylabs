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
  run(): Promise<D1Result>
}
export interface D1Result {
  meta: { last_row_id: number; changes: number }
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
