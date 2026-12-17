// For the replay page tests: the one place they open /replay and touch what it saved in this
// browser. A test seeds its Study or import here, opens the page here and reads back what the
// page saved here, never through browser storage itself, so moving where Studies are kept
// changes only this file.
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router'
import { expect, vi } from 'vitest'
import App from '../App.tsx'
import type { GameRecord } from '../game/solver.ts'
import type { Session } from '../replay/session.ts'
import {
  deleteAllStudies,
  listStudies,
  newSavedStudy,
  plainName,
  saveStudy,
} from '../replay/studies.ts'
import type { Study, StudyGoal, StudyNote } from '../replay/study.ts'

/** The Saved Study seeded last: `openReplay()` opens it. */
let seeded: string | null = null

/** Forgets everything saved in this browser: every Saved Study and the page's other saved
 *  choices (decklist, tab). Writes made after it (a seed, the page's saves) come after it. */
export function forgetSaved() {
  localStorage.clear()
  seeded = null
  void deleteAllStudies()
}

/** A Study as saved, possibly from before notes or goals. */
export interface SeedStudy {
  record: GameRecord
  notes?: StudyNote[]
  goals?: StudyGoal[]
}

function seed(session: Session): string {
  const saved = newSavedStudy(session, plainName(new Date()))
  seeded = saved.id
  void saveStudy(saved)
  return saved.id
}

/** Saves this Study as a Saved Study, the one the next `openReplay()` opens; returns its id. */
export function seedStudy(study: SeedStudy): string {
  return seed({ kind: 'study', study: study as Study })
}

/** Saves this import (as the page saved it, or a changed copy) as a Saved Study, the one the
 *  next `openReplay()` opens. */
export function seedImport(session: Extract<Session, { kind: 'import' }>): string {
  return seed(session)
}

/** Saves this session where the site kept its one session before Your Studies. */
export function seedOldSession(session: unknown) {
  localStorage.setItem('porytools.replay.session', JSON.stringify(session))
}

/** Makes every save fail as a full storage does. */
export function fillStorage() {
  return vi.spyOn(IDBObjectStore.prototype, 'put').mockImplementation(() => {
    throw new DOMException('The quota has been exceeded.', 'QuotaExceededError')
  })
}

/** What the page saved last opened (the most recent Saved Study), as saved, or null when
 *  nothing is saved. */
export async function savedSession(): Promise<any> {
  const [last] = await listStudies()
  return last?.session ?? null
}

/** The Study the page saved last opened. */
export async function savedStudy(): Promise<Study> {
  const saved = await savedSession()
  if (saved?.kind !== 'study') throw new Error('No Study is saved')
  return saved.study as Study
}

/** Opens the app at this path, as a visit would: by default the Study seeded last, or the
 *  start options when none is. */
export function openReplay(path = seeded ? `/replay/${seeded}` : '/replay') {
  router = createMemoryRouter([{ path: '*', element: <App /> }], { initialEntries: [path] })
  return render(<RouterProvider router={router} />)
}

let router: ReturnType<typeof createMemoryRouter> | null = null

/** The browser's Back. */
export function goBack() {
  act(() => void router?.navigate(-1))
}

/** Opens the Saved Study the page saved last opened, as a reload of its page would. */
export async function reloadReplay() {
  const [last] = await listStudies()
  if (!last) throw new Error('No Study is saved')
  return openReplay(`/replay/${last.id}`)
}

/** Opens one of the menu bar's menus (File, View) and returns it. */
export function openMenu(label: string): HTMLElement {
  fireEvent.click(screen.getByRole('button', { name: label }))
  return screen.getByRole('menu', { name: label })
}

/** Picks an item from one of the menu bar's menus. */
export function pickMenuItem(menu: string, item: string) {
  const list = openMenu(menu)
  const items = [...list.querySelectorAll<HTMLElement>('[role^=menuitem]')]
  const found = items.find((i) => i.textContent?.replace(/^●/, '') === item)
  if (!found) throw new Error(`No ${item} in ${menu}`)
  fireEvent.click(found)
}

/** The menu bar's logo: home, the list. */
export function goHome() {
  fireEvent.click(screen.getByRole('link', { name: 'porytools' }))
}

/** File ▸ Copy Study, once copied. */
export async function copyStudy() {
  pickMenuItem('File', 'Copy Study')
  await screen.findByText('Study copied')
}

/** Waits for an import's finished record: no intro or question, the timeline shown. */
export async function finished() {
  await waitFor(() => {
    expect(screen.queryByRole('region', { name: 'Import question' })).toBeNull()
    expect(screen.queryByRole('region', { name: 'A few questions before the replay' })).toBeNull()
    expect(screen.getByRole('slider', { name: 'Action' })).toBeInTheDocument()
  })
}
