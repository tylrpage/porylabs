import { IDBFactory } from 'fake-indexeddb'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { GameRecord } from '../game/solver.ts'
import type { Session } from './session.ts'

// A fresh browser each test: an empty IndexedDB, empty localStorage, and the module loaded
// anew (it keeps one connection).
let studies: typeof import('./studies.ts')
beforeEach(async () => {
  vi.stubGlobal('indexedDB', new IDBFactory())
  localStorage.clear()
  vi.resetModules()
  studies = await import('./studies.ts')
})
afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

const record = { nodes: [] } as unknown as GameRecord
const study = (text: string): Session => ({
  kind: 'study',
  study: { record, notes: [{ node: null, text }], goals: [] },
})

describe('Saved Studies', () => {
  it('saves a Study and gets it back by id', async () => {
    const saved = studies.newSavedStudy(study('first'), 'Abra · Dec 17', new Date(2026, 11, 17))
    expect(saved.name).toBe('Abra · Dec 17')
    expect(await studies.saveStudy(saved)).toBe('saved')
    expect(await studies.getStudy(saved.id)).toEqual(saved)
    expect(await studies.getStudy('no-such-id')).toBeNull()
  })

  it('lists every Saved Study, most recently opened first', async () => {
    const older = studies.newSavedStudy(study('older'), 'older', new Date(2026, 11, 16))
    const newer = studies.newSavedStudy(study('newer'), 'newer', new Date(2026, 11, 17))
    await studies.saveStudy(newer)
    await studies.saveStudy(older)
    expect((await studies.listStudies()).map((s) => s.id)).toEqual([newer.id, older.id])
    // Opening the older one again puts it first.
    await studies.saveStudy({ ...older, opened: new Date(2026, 11, 18).getTime() })
    expect((await studies.listStudies()).map((s) => s.id)).toEqual([older.id, newer.id])
  })

  it('deletes a Saved Study', async () => {
    const a = studies.newSavedStudy(study('a'), 'a')
    const b = studies.newSavedStudy(study('b'), 'b')
    await studies.saveStudy(a)
    await studies.saveStudy(b)
    await studies.deleteStudy(a.id)
    expect((await studies.listStudies()).map((s) => s.id)).toEqual([b.id])
    expect(await studies.getStudy(a.id)).toBeNull()
  })

  it('makes the one session localStorage kept before the first Saved Study', async () => {
    // As saved before Your Studies, from before notes and goals.
    localStorage.setItem(
      'porytools.replay.session',
      JSON.stringify({ kind: 'study', study: { record } }),
    )
    const list = await studies.listStudies()
    expect(list).toHaveLength(1)
    expect(list[0].session).toEqual({ kind: 'study', study: { record, notes: [], goals: [] } })
    expect(list[0].name).toMatch(/^Study - /)
    // Moved, not copied: the next visit doesn't add it again.
    expect(localStorage.getItem('porytools.replay.session')).toBeNull()
    vi.resetModules()
    const again = await import('./studies.ts')
    expect(await again.listStudies()).toHaveLength(1)
  })

  it('reports a full storage', async () => {
    vi.spyOn(IDBObjectStore.prototype, 'put').mockImplementation(() => {
      throw new DOMException('The quota has been exceeded.', 'QuotaExceededError')
    })
    expect(await studies.saveStudy(studies.newSavedStudy(study('big'), 'big'))).toBe('full')
    expect(studies.STORAGE_FULL).toBe(
      "Couldn't save: this browser's storage for porytools is full. Delete a Study you don't need.",
    )
  })

  it('asks the browser to keep its storage', async () => {
    const persist = vi.fn(() => Promise.resolve(true))
    vi.stubGlobal('navigator', { ...navigator, storage: { persist } })
    await studies.saveStudy(studies.newSavedStudy(study('kept'), 'kept'))
    expect(persist).toHaveBeenCalled()
  })
})
