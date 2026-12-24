// Opening a share link (docs/replay-viewer.md, "Share links (M6.5)", "Opening a link"): the
// link's Replay file is fetched and read; a Saved Replay that holds the link, its content
// unedited since, is the one to open, else the file becomes a new Saved Replay.
import type { CardDb } from '../cards/db.ts'
import { parseDecklist } from '../deck/parse.ts'
import type { GameRecord, Solver } from '../game/solver.ts'
import type { NoteAt } from './replay.ts'
import { readReplayFile } from './replayFile.ts'
import type { SavedReplay } from './replays.ts'
import { migrate, type Session } from './session.ts'
import { contentFingerprint } from './share.ts'

/** Why a link didn't open, said on the page. */
export const LINK_MISSING = "This link doesn't exist, or its sharer stopped sharing it."
export const LINK_OFFLINE = "Couldn't reach porylabs: you may be offline."
export const LINK_FAILED = "The shared Replay couldn't be loaded. Try again shortly."

/** The link's Replay, read: its name (null: none) and session, or why it can't open. */
export type FetchedShare = { name: string | null; session: Session } | { error: string }

/** The bytes as text: gzip unzipped, anything else (a browser that unzipped it already)
 *  as it is. */
async function unzip(bytes: ArrayBuffer): Promise<string> {
  const head = new Uint8Array(bytes, 0, Math.min(2, bytes.byteLength))
  if (head[0] !== 0x1f || head[1] !== 0x8b) return new TextDecoder().decode(bytes)
  const stream = new Response(bytes).body!.pipeThrough(new DecompressionStream('gzip'))
  return new Response(stream).text()
}

/** GET /api/share/<id>: the link's Replay file, read. */
export async function fetchShare(id: string): Promise<FetchedShare> {
  let response: Response
  try {
    response = await fetch(`/api/share/${encodeURIComponent(id)}`)
  } catch {
    return { error: LINK_OFFLINE }
  }
  if (response.status === 404) return { error: LINK_MISSING }
  if (!response.ok) return { error: LINK_FAILED }
  let text: string
  try {
    text = await unzip(await response.arrayBuffer())
  } catch {
    return { error: LINK_FAILED }
  }
  return readReplayFile(text)
}

/** The record a session shows on the board: a Replay's, the one the player added to, or the one a
 *  finished import made (imported again, as its page does); null for an import at its questions, or one that no
 *  longer imports. */
export function sessionRecord(solver: Solver, db: CardDb, session: Session): GameRecord | null {
  if (session.kind === 'replay') return session.replay.record
  if (session.stage !== 'done') return null
  if (session.added) return session.added.record
  const decklist = parseDecklist(session.deck, db).lines.map(
    (l) => [l.printId, l.count] as [string, number],
  )
  try {
    return solver.importLive(session.log, db, {
      decklist,
      prizes: session.prizes,
      played: session.played,
      answers: session.answers,
    }).record
  } catch {
    return null
  }
}

/** The fingerprint of a session's content, as File ▸ Share link… takes it (with the record a
 *  finished import made), and the record it shows. */
export function sessionFingerprint(
  solver: Solver,
  db: CardDb,
  name: string,
  session: Session,
): { fingerprint: string; record: GameRecord | null } {
  const record = sessionRecord(solver, db, session)
  const made = session.kind === 'import' && record ? record : undefined
  return { fingerprint: contentFingerprint(name, session, made), record }
}

/** The Saved Replay that holds link `id` with its content unedited since it was shared or
 *  opened (the most recently opened, if several), and the record it shows; or null. */
export function unedited(
  solver: Solver,
  db: CardDb,
  saved: readonly SavedReplay[],
  id: string,
): { saved: SavedReplay; record: GameRecord | null } | null {
  for (const s of saved) {
    const links = (s.shares ?? []).filter((link) => link.id === id)
    if (links.length === 0) continue
    const { fingerprint, record } = sessionFingerprint(solver, db, s.name, migrate(s.session))
    if (links.some((link) => link.fingerprint === fingerprint)) return { saved: s, record }
  }
  return null
}

/** `?at`'s node when it is one of the record's, else the start (null). */
export function linkNode(at: string | null, record: GameRecord | null): NoteAt {
  if (at === null || !/^\d+$/.test(at) || !record) return null
  const node = Number(at)
  return node < record.nodes.length ? node : null
}
