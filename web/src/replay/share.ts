// Share links (docs/replay-viewer.md, "Share links (M6.5)"; ADR 0015): a Saved Replay's links,
// its content's fingerprint, and the upload that makes one. The upload is the Replay file
// File ▸ Export writes, gzipped; the server answers its id and the token that stops it.
import type { GameRecord } from '../game/solver.ts'
import { FIRST_VERSION, replayFileValue } from './replayFile.ts'
import type { Session } from './session.ts'

/** A link a Saved Replay was shared as or opened from. Kept with the Saved Replay in this
 *  browser, never in a Replay file. */
export interface ShareLink {
  /** The link's id: the page is `/s/<id>`. */
  id: string
  /** The fingerprint of what was shared (contentFingerprint). */
  fingerprint: string
  /** When it was made or opened (ms since the epoch). */
  when: number
  /** The secret that stops it: only on links this browser made. */
  token?: string
}

/** 53 bits of a plain string hash (cyrb53), as 14 hex digits. Not `crypto.subtle`, which an
 *  `http://` LAN address (phone debugging) doesn't have. */
function hash53(text: string): string {
  let h1 = 0xdeadbeef
  let h2 = 0x41c6ce57
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i)
    h1 = Math.imul(h1 ^ c, 2654435761)
    h2 = Math.imul(h2 ^ c, 1597334677)
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909)
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909)
  return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(16).padStart(14, '0')
}

/** The fingerprint of a Replay's content: a hash of its Replay file without its name, so
 *  renaming, starring and the position left at don't change it. Nor does the file's version (it is
 *  hashed as the first one's), so links made before a format change still match. */
export function contentFingerprint(name: string, session: Session, made?: GameRecord): string {
  const { name: _name, ...rest } = replayFileValue(name, session, made) as { name: string }
  return hash53(JSON.stringify({ ...rest, version: FIRST_VERSION }))
}

/** The newest link this browser made for content with this fingerprint, or null. */
export function madeLinkFor(shares: readonly ShareLink[], fingerprint: string): ShareLink | null {
  const mine = shares.filter((s) => s.token !== undefined && s.fingerprint === fingerprint)
  return mine.reduce<ShareLink | null>((a, b) => (a && a.when >= b.when ? a : b), null)
}

/** Why a link wasn't made. */
export type ShareError = 'offline' | 'tooMany' | 'tooBig' | 'failed'

async function gzip(text: string): Promise<ArrayBuffer> {
  const stream = new Response(text).body!.pipeThrough(new CompressionStream('gzip'))
  return new Response(stream).arrayBuffer()
}

/** Uploads this Replay file (its text, as Export writes it) as a new share link. */
export async function createShare(
  file: string,
): Promise<{ id: string; token: string } | { error: ShareError }> {
  const body = await gzip(file)
  let response: Response
  try {
    response = await fetch('/api/share', {
      method: 'POST',
      headers: { 'Content-Type': 'application/gzip' },
      body,
    })
  } catch {
    return { error: 'offline' }
  }
  if (response.status === 413) return { error: 'tooBig' }
  if (response.status === 429) return { error: 'tooMany' }
  if (!response.ok) return { error: 'failed' }
  try {
    const { id, token } = (await response.json()) as { id: unknown; token: unknown }
    if (typeof id === 'string' && typeof token === 'string') return { id, token }
  } catch {
    // Falls through: an answer that isn't the server's.
  }
  return { error: 'failed' }
}

/** The links this browser made (those with a token, which stops them). */
export function madeLinks(shares: readonly ShareLink[] | undefined): ShareLink[] {
  return (shares ?? []).filter((s) => s.token !== undefined)
}

/** Why a link wasn't stopped. */
export type StopError = 'offline' | 'failed'

/** Stops a link this browser made: deletes it from porylabs with its token. A link the
 *  server no longer has (404: stopped elsewhere, or cleared out) counts as stopped, since
 *  nothing opens at it any more. */
export async function stopShare(link: ShareLink): Promise<'stopped' | { error: StopError }> {
  let response: Response
  try {
    response = await fetch(`/api/share/${encodeURIComponent(link.id)}`, {
      method: 'DELETE',
      headers: { Authorization: `Bearer ${link.token ?? ''}` },
    })
  } catch {
    return { error: 'offline' }
  }
  return response.ok || response.status === 404 ? 'stopped' : { error: 'failed' }
}

/** Stops every link this browser made in `shares`, one after another. `left` is `shares`
 *  without the ones stopped; `error` is the first failure, or null when all stopped. */
export async function stopMadeLinks(
  shares: readonly ShareLink[] | undefined,
): Promise<{ left: ShareLink[]; error: StopError | null }> {
  let left = [...(shares ?? [])]
  let error: StopError | null = null
  for (const link of madeLinks(shares)) {
    const result = await stopShare(link)
    if (result === 'stopped') left = left.filter((s) => s !== link)
    else error ??= result.error
  }
  return { left, error }
}

/** Why a stop failed, said to the player. */
export const STOP_FAILED: Record<StopError, string> = {
  offline: "Couldn't reach porylabs: you may be offline.",
  failed: "The link couldn't be stopped. Try again shortly.",
}

/** Why Delete stopped short: a link it couldn't stop, so the Replay (and its token) stays. */
export function deleteFailed(error: StopError): string {
  return `${STOP_FAILED[error]} The Replay wasn't deleted.`
}

/** Delete's offer to stop a Replay's links ("Also stop sharing its link?", "… its 2 links?"). */
export function stopOffer(n: number): string {
  return n === 1 ? 'Also stop sharing its link?' : `Also stop sharing its ${n} links?`
}

/** The link on this site: `/s/<id>`, with `?at=<node>` when it opens past the start. */
export function shareUrl(origin: string, id: string, at: number | null): string {
  return `${origin}/s/${id}${at === null ? '' : `?at=${at}`}`
}

/** A turn's label mid-sentence ("Your turn 3" → "your turn 3"); a player's name stays. */
export function turnWords(turn: string): string {
  return turn.startsWith('Player ') ? turn : turn.charAt(0).toLowerCase() + turn.slice(1)
}
