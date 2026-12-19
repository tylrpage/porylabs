import { IDBFactory } from 'fake-indexeddb'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import type { Session } from './session.ts'

// A fresh browser each test: an empty IndexedDB, empty localStorage, and the module loaded
// anew (it keeps one connection).
let replays: typeof import('./replays.ts')
beforeEach(async () => {
  vi.stubGlobal('indexedDB', new IDBFactory())
  localStorage.clear()
  vi.resetModules()
  replays = await import('./replays.ts')
})
afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

const record = { nodes: [] } as unknown as GameRecord
const replay = (text: string): Session => ({
  kind: 'replay',
  replay: { record, notes: [{ node: null, text }], goals: [] },
})

describe('Saved Replays', () => {
  it('saves a Replay and gets it back by id', async () => {
    const saved = replays.newSavedReplay(replay('first'), 'Abra · Dec 17', new Date(2026, 11, 17))
    expect(saved.name).toBe('Abra · Dec 17')
    expect(await replays.saveReplay(saved)).toBe('saved')
    expect(await replays.getReplay(saved.id)).toEqual(saved)
    expect(await replays.getReplay('no-such-id')).toBeNull()
  })

  it('lists every Saved Replay, most recently opened first', async () => {
    const older = replays.newSavedReplay(replay('older'), 'older', new Date(2026, 11, 16))
    const newer = replays.newSavedReplay(replay('newer'), 'newer', new Date(2026, 11, 17))
    await replays.saveReplay(newer)
    await replays.saveReplay(older)
    expect((await replays.listReplays()).map((s) => s.id)).toEqual([newer.id, older.id])
    // Opening the older one again puts it first.
    await replays.saveReplay({ ...older, opened: new Date(2026, 11, 18).getTime() })
    expect((await replays.listReplays()).map((s) => s.id)).toEqual([older.id, newer.id])
  })

  it('deletes a Saved Replay', async () => {
    const a = replays.newSavedReplay(replay('a'), 'a')
    const b = replays.newSavedReplay(replay('b'), 'b')
    await replays.saveReplay(a)
    await replays.saveReplay(b)
    await replays.deleteReplay(a.id)
    expect((await replays.listReplays()).map((s) => s.id)).toEqual([b.id])
    expect(await replays.getReplay(a.id)).toBeNull()
  })

  it('makes the one session localStorage kept before the first Saved Replay', async () => {
    // As saved before Your Replays, from before notes and goals.
    localStorage.setItem(
      'porylabs.replay.session',
      JSON.stringify({ kind: 'replay', replay: { record } }),
    )
    const list = await replays.listReplays()
    expect(list).toHaveLength(1)
    expect(list[0].session).toEqual({ kind: 'replay', replay: { record, notes: [], goals: [] } })
    expect(list[0].name).toMatch(/^Replay - /)
    // Moved, not copied: the next visit doesn't add it again.
    expect(localStorage.getItem('porylabs.replay.session')).toBeNull()
    vi.resetModules()
    const again = await import('./replays.ts')
    expect(await again.listReplays()).toHaveLength(1)
  })

  it('reports a full storage', async () => {
    vi.spyOn(IDBObjectStore.prototype, 'put').mockImplementation(() => {
      throw new DOMException('The quota has been exceeded.', 'QuotaExceededError')
    })
    expect(await replays.saveReplay(replays.newSavedReplay(replay('big'), 'big'))).toBe('full')
    expect(replays.STORAGE_FULL).toBe(
      "Couldn't save: this browser's storage for porylabs is full. Delete a Replay you don't need.",
    )
  })

  it('asks the browser to keep its storage', async () => {
    const persist = vi.fn(() => Promise.resolve(true))
    vi.stubGlobal('navigator', { ...navigator, storage: { persist } })
    await replays.saveReplay(replays.newSavedReplay(replay('kept'), 'kept'))
    expect(persist).toHaveBeenCalled()
  })
})
