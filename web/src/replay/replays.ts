// Your Replays: every Replay is a Saved Replay, kept in this browser's IndexedDB after every
// change (docs/replay-viewer.md, "Getting in and out (M6.3)"). The one session localStorage
// kept before becomes the first Saved Replay. Every call goes through one connection, so
// reads and writes run in the order they were made.
import { migrate, type Session } from './session.ts'
import type { NoteAt } from './replay.ts'
import type { ShareLink } from './share.ts'

export interface SavedReplay {
  /** Its id in this browser: the page is `/replay/<id>`. */
  id: string
  name: string
  /** When it was last opened (ms since the epoch). */
  opened: number
  /** When it was made (ms since the epoch); none on Replays saved before this was kept. */
  created?: number
  /** The Replay, or an import (at its questions, or done). */
  session: Session
  /** Where an import at its questions is, for the list: question 0 is the intro. */
  progress?: ImportProgress
  pictures?: ReplayPictures
  /** Starred: listed before the rest in Your Replays. */
  favorite?: boolean
  /** The node the board showed when it was left (null: the start), where it opens again;
   *  none opens at the start. Kept in this browser only, never in a Replay file. */
  at?: NoteAt
  /** The share links it was shared as or opened from (share.ts). Kept in this browser only,
   *  never in a Replay file. */
  shares?: ShareLink[]
}

/** The cards pictured on a Saved Replay's tile: each side's main Pokémon, the same ones its
 *  name was made from (replayName.ts), as prints; null shows a card back. Made when the Replay
 *  is made, and again each time it opens; none yet shows two backs. */
export interface ReplayPictures {
  yours: string | null
  theirs: string | null
}

export interface ImportProgress {
  question: number
  of: number
}

/** A save that didn't happen: the browser's storage for the site is full, or there is no
 *  storage at all (private mode, blocked site data). */
export type SaveResult = 'saved' | 'full' | 'unavailable'

export const STORAGE_FULL =
  "Couldn't save: this browser's storage for porylabs is full. Delete a Replay you don't need."

/** Why a new Replay opened unsaved: what it means, and what keeps a copy. */
export const UNSAVED_FULL =
  "This Replay isn't saved: this browser's storage for porylabs is full. Leaving or reloading loses it. Export it to keep a copy, or delete a Replay you don't need."
export const UNSAVED_UNAVAILABLE =
  "This Replay isn't saved: this browser isn't keeping data for porylabs (a private window, or site data blocked). Leaving or reloading loses it. Export it to keep a copy."

/** New Replays the storage refused, kept in this page's memory only: opened at their own
 *  address all the same, and gone when the page is left or reloaded. */
const unsaved = new Map<string, { saved: SavedReplay; result: Exclude<SaveResult, 'saved'> }>()

const DB_NAME = 'porylabs'
const STORE = 'replays'
/** Where the one session was kept before Your Replays. */
const OLD_SESSION_KEY = 'porylabs.replay.session'

let opening: Promise<IDBDatabase> | null = null

function open(): Promise<IDBDatabase> {
  opening ??= new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, 2)
    request.onupgradeneeded = () => {
      const db = request.result
      // Version 1 kept them as "studies", before the rename; those are dropped.
      if (db.objectStoreNames.contains('studies')) db.deleteObjectStore('studies')
      if (!db.objectStoreNames.contains(STORE)) db.createObjectStore(STORE, { keyPath: 'id' })
    }
    request.onsuccess = () => {
      const db = request.result
      // Another tab upgrading: let it, and reconnect on the next call.
      db.onversionchange = () => {
        db.close()
        opening = null
      }
      resolve(db)
    }
    request.onerror = () => reject(request.error ?? new Error('IndexedDB failed to open'))
  })
  opening.catch(() => {
    opening = null
  })
  return opening
}

let moving: Promise<void> | null = null

/** The connection, once the session localStorage kept before (if any) is a Saved Replay.
 *  Checked on every call, so it moves whenever it shows up. */
async function ready(): Promise<IDBDatabase> {
  const db = await open()
  moving ??= moveOldSession(db).finally(() => {
    moving = null
  })
  await moving
  return db
}

/** The session localStorage kept before becomes the first Saved Replay. */
async function moveOldSession(db: IDBDatabase): Promise<void> {
  let text: string | null = null
  try {
    text = localStorage.getItem(OLD_SESSION_KEY)
  } catch {
    return
  }
  if (!text) return
  let session: Session
  try {
    session = migrate(JSON.parse(text) as Session)
  } catch {
    localStorage.removeItem(OLD_SESSION_KEY)
    return
  }
  const now = new Date()
  const result = await put(db, newSavedReplay(session, plainName(now), now))
  if (result === 'saved') localStorage.removeItem(OLD_SESSION_KEY)
}

function done(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve()
    tx.onabort = tx.onerror = () => reject(tx.error ?? new Error('IndexedDB transaction failed'))
  })
}

function isFull(e: unknown): boolean {
  return e instanceof DOMException && e.name === 'QuotaExceededError'
}

async function put(db: IDBDatabase, saved: SavedReplay): Promise<SaveResult> {
  try {
    const tx = db.transaction(STORE, 'readwrite')
    tx.objectStore(STORE).put(saved)
    await done(tx)
    return 'saved'
  } catch (e) {
    return isFull(e) ? 'full' : 'unavailable'
  }
}

function request<T>(r: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    r.onsuccess = () => resolve(r.result)
    r.onerror = () => reject(r.error ?? new Error('IndexedDB request failed'))
  })
}

let persistAsked = false

/** Asks the browser to keep the site's storage, once a visit. */
function askToPersist() {
  if (persistAsked) return
  persistAsked = true
  try {
    void navigator.storage?.persist?.().catch(() => {})
  } catch {
    // Not offered: the storage stays best-effort.
  }
}

/** A short random id, made without `crypto.randomUUID` (secure pages only). */
function newId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(8))
  return Array.from(bytes, (b) => b.toString(36).padStart(2, '0')).join('')
}

/** The name of a Replay with none from its decks (the session kept before Your Replays):
 *  "Replay - Dec 17". */
export function plainName(date: Date): string {
  return `Replay - ${date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })}`
}

/** A new Saved Replay for this session with this name (replayName.ts), opened now (not saved
 *  yet). */
export function newSavedReplay(session: Session, name: string, now = new Date()): SavedReplay {
  return { id: newId(), name, opened: now.getTime(), created: now.getTime(), session }
}

/** Saves (or replaces) a Saved Replay. A Replay kept unsaved stays in memory, updated,
 *  until a save works. */
export async function saveReplay(saved: SavedReplay): Promise<SaveResult> {
  askToPersist()
  const held = unsaved.get(saved.id)
  if (held) held.saved = saved
  let result: SaveResult
  try {
    result = await put(await ready(), saved)
  } catch {
    result = 'unavailable'
  }
  if (result === 'saved') unsaved.delete(saved.id)
  return result
}

/** Saves a new Replay; when the storage refuses, keeps it in memory instead, so it opens
 *  unsaved at its own address. */
export async function saveNewReplay(saved: SavedReplay): Promise<SaveResult> {
  const result = await saveReplay(saved)
  if (result !== 'saved') unsaved.set(saved.id, { saved, result })
  return result
}

/** The new Replay with this id that the storage refused, and why, or null. */
export function unsavedReplay(
  id: string,
): { saved: SavedReplay; result: Exclude<SaveResult, 'saved'> } | null {
  return unsaved.get(id) ?? null
}

/** Every Saved Replay, most recently opened first. */
export async function listReplays(): Promise<SavedReplay[]> {
  try {
    const db = await ready()
    const all = await request(
      db.transaction(STORE).objectStore(STORE).getAll() as IDBRequest<SavedReplay[]>,
    )
    return all.sort((a, b) => b.opened - a.opened)
  } catch {
    return []
  }
}

/** The Saved Replay with this id, or null when this browser doesn't have it. */
export async function getReplay(id: string): Promise<SavedReplay | null> {
  try {
    const db = await ready()
    const saved = await request(
      db.transaction(STORE).objectStore(STORE).get(id) as IDBRequest<SavedReplay | undefined>,
    )
    if (!saved) return null
    saved.session = migrate(saved.session)
    return saved
  } catch {
    return null
  }
}

export async function deleteReplay(id: string): Promise<void> {
  unsaved.delete(id)
  try {
    const db = await ready()
    const tx = db.transaction(STORE, 'readwrite')
    tx.objectStore(STORE).delete(id)
    await done(tx)
  } catch {
    // Nothing to delete from.
  }
}

/** Forgets every Saved Replay (tests start from an empty browser with it). */
export async function deleteAllReplays(): Promise<void> {
  unsaved.clear()
  try {
    const db = await ready()
    const tx = db.transaction(STORE, 'readwrite')
    tx.objectStore(STORE).clear()
    await done(tx)
  } catch {
    // Nothing to forget.
  }
}
