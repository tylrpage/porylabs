// POST /api/share: store a Replay file as a share link (docs/replay-viewer.md, "Share links
// (M6.5)", "The server"; ADR 0015). The body is the Replay file gzipped, exactly as the
// browser will get it back; the answer is the link's id and the token that stops it.
//
// Refused: over MAX_SENT_BYTES as sent or MAX_UNZIPPED_BYTES unzipped (413), anything but a
// porylabs Replay file (400), and a visitor's share past RATE_LIMIT within RATE_WINDOW_MS
// (429). A visitor is a hash of their IP address, kept only in `sends` and only for the
// window. Only the token's SHA-256 is stored.

import { json, sha256Hex, visitorOf, type D1Database } from '../../_lib/server.ts'

export interface Env {
  SHARES: D1Database
}

export const MAX_SENT_BYTES = 1_000_000
export const MAX_UNZIPPED_BYTES = 5_000_000
/** Links one visitor can make in a window. */
export const RATE_LIMIT = 10
export const RATE_WINDOW_MS = 60_000

/** Must match FORMAT in src/replay/replayFile.ts (not imported: it would bundle the app). */
const REPLAY_FORMAT = 'porylabs-replay'

const ID_LENGTH = 11
const TOKEN_LENGTH = 22
const BASE62 = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz'

/** `length` random base62 characters, each uniform (bytes past 247 are drawn again). */
export function randomBase62(length: number): string {
  let out = ''
  while (out.length < length) {
    for (const byte of crypto.getRandomValues(new Uint8Array(length * 2))) {
      if (byte < 248 && out.length < length) out += BASE62[byte % 62]
    }
  }
  return out
}

/** YYYY-MM-DD in UTC. */
export const dayOf = (now: number) => new Date(now).toISOString().slice(0, 10)

const tooBig = () => json(413, { error: 'tooBig' })
const notAReplay = () => json(400, { error: 'notAReplay' })

/** The body unzipped as text, 'tooBig' once it passes the cap, or null if it isn't gzip. */
async function gunzip(bytes: ArrayBuffer): Promise<string | 'tooBig' | null> {
  const reader = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip')).getReader()
  const chunks: Uint8Array[] = []
  let size = 0
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      size += value.byteLength
      if (size > MAX_UNZIPPED_BYTES) {
        await reader.cancel()
        return 'tooBig'
      }
      chunks.push(value)
    }
  } catch {
    return null
  }
  const all = new Uint8Array(size)
  let at = 0
  for (const chunk of chunks) {
    all.set(chunk, at)
    at += chunk.byteLength
  }
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(all)
  } catch {
    return null
  }
}

/** The Replay file's name, or null when the text isn't a porylabs Replay file. */
function replayName(text: string): string | null {
  try {
    const value: unknown = JSON.parse(text)
    if (typeof value !== 'object' || value === null) return null
    const { format, name } = value as { format?: unknown; name?: unknown }
    if (format !== REPLAY_FORMAT) return null
    return typeof name === 'string' ? name : ''
  } catch {
    return null
  }
}

/** The handler, with the clock passed in for tests. */
export async function handleShare(
  { request, env }: { request: Request; env: Env },
  now: number,
): Promise<Response> {
  const declared = Number(request.headers.get('Content-Length'))
  if (declared > MAX_SENT_BYTES) return tooBig()
  const bytes = await request.arrayBuffer()
  if (bytes.byteLength > MAX_SENT_BYTES) return tooBig()
  const text = await gunzip(bytes)
  if (text === 'tooBig') return tooBig()
  const name = text === null ? null : replayName(text)
  if (name === null) return notAReplay()

  const db = env.SHARES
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

  const id = randomBase62(ID_LENGTH)
  const token = randomBase62(TOKEN_LENGTH)
  const day = dayOf(now)
  // 62^11 ids: a clash is never expected; if one came, the primary key refuses it (500).
  await db.batch([
    db.prepare('INSERT INTO sends (visitor, at) VALUES (?, ?)').bind(visitor, now),
    db
      .prepare(
        'INSERT INTO shares (id, name, file, token_hash, created, last_opened) VALUES (?, ?, ?, ?, ?, ?)',
      )
      .bind(id, name, bytes, await sha256Hex(token), day, day),
  ])
  return json(201, { id, token })
}

export const onRequestPost = (context: { request: Request; env: Env }) =>
  handleShare(context, Date.now())
