// For the replay page tests: the one place they open /replay and touch what it saved in this
// browser. A test seeds its Study or import here, opens the page here and reads back what the
// page saved here, never through browser storage itself, so moving where Studies are kept
// changes only this file.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router'
import { expect, vi } from 'vitest'
import App from '../App.tsx'
import { SAMPLES } from '../game/samples.ts'
import type { GameRecord } from '../game/solver.ts'
import type { Session } from '../replay/session.ts'
import {
  deleteAllStudies,
  listStudies,
  newSavedStudy,
  plainName,
  saveStudy,
  type StudyPictures,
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

/** Opens one of the sample records (game/samples.ts) as a Saved Study, from a fresh visit. */
export async function openSample(name: RegExp) {
  const sample = SAMPLES.find((x) => name.test(x.name))
  if (!sample) throw new Error(`No sample matches ${name}`)
  cleanup()
  seedStudy({ record: JSON.parse(sample.json) })
  openReplay()
  await screen.findByRole('slider', { name: 'Action' })
}

/** Saves this import (as the page saved it, or a changed copy) as a Saved Study, the one the
 *  next `openReplay()` opens. */
export function seedImport(session: Extract<Session, { kind: 'import' }>): string {
  return seed(session)
}

/** Saves this session as a Saved Study with this name, last opened at `opened`, without
 *  making it the one `openReplay()` opens. Resolves once it's saved. `made` changes when it
 *  was made (else when it was opened) and its tile's pictures. */
export async function seedSaved(
  session: Session,
  name: string,
  opened: Date,
  made: { created?: Date; pictures?: StudyPictures } = {},
) {
  const saved = newSavedStudy(session, name, made.created ?? opened)
  await saveStudy({ ...saved, opened: opened.getTime(), pictures: made.pictures })
}

/** Saves this session where the site kept its one session before Your Studies. */
export function seedOldSession(session: unknown) {
  localStorage.setItem('porylabs.replay.session', JSON.stringify(session))
}

/** Makes every save fail as a full storage does. */
export function fillStorage() {
  return vi.spyOn(IDBObjectStore.prototype, 'put').mockImplementation(() => {
    throw new DOMException('The quota has been exceeded.', 'QuotaExceededError')
  })
}

/** Makes every save fail as a browser that keeps no data for the site does (a private
 *  window, blocked site data). */
export function turnOffStorage() {
  return vi.spyOn(IDBObjectStore.prototype, 'put').mockImplementation(() => {
    throw new DOMException(
      'The operation failed for reasons unrelated to the database.',
      'UnknownError',
    )
  })
}

/** What the page saved last opened (the most recent Saved Study), as saved, or null when
 *  nothing is saved. */
export async function savedSession(): Promise<any> {
  const [last] = await listStudies()
  return last?.session ?? null
}

/** The node the Saved Study the page saved last opened will reopen at, as saved (null: the
 *  start; undefined: none kept). */
export async function savedAt(): Promise<number | null | undefined> {
  const [last] = await listStudies()
  return last?.at
}

/** The Study the page saved last opened. */
export async function savedStudy(): Promise<Study> {
  const saved = await savedSession()
  if (saved?.kind !== 'study') throw new Error('No Study is saved')
  return saved.study as Study
}

/** Opens the app at this path, as a visit would: by default the Study seeded last, or the
 *  start options when none is. */
export function openReplay(path = seeded ? `/replay/${seeded}` : '/replay/new') {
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
  fireEvent.click(screen.getByRole('link', { name: 'porylabs' }))
}

/** A Study file, as Export downloads it. */
export interface Exported {
  fileName: string
  text: string
}

/** The file `act` downloads (File ▸ Export, Download report). */
export async function captureDownload(act: () => void): Promise<Exported> {
  let blob: Blob | null = null
  let fileName = ''
  const had = { create: URL.createObjectURL, revoke: URL.revokeObjectURL }
  URL.createObjectURL = (b: Blob | MediaSource) => {
    blob = b as Blob
    return 'blob:download'
  }
  URL.revokeObjectURL = () => {}
  const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (
    this: HTMLAnchorElement,
  ) {
    fileName = this.download
  })
  try {
    act()
  } finally {
    click.mockRestore()
    URL.createObjectURL = had.create
    URL.revokeObjectURL = had.revoke
  }
  if (!blob) throw new Error('Nothing was downloaded')
  return { fileName, text: await (blob as Blob).text() }
}

/** File ▸ Export: the file it downloads. */
export function exportStudy(): Promise<Exported> {
  return captureDownload(() => pickMenuItem('File', 'Export'))
}

/** The open Report dialog. */
export function reportDialog(): HTMLElement {
  return screen.getByRole('dialog', { name: 'Report a problem' })
}

/** The Report dialog's Download report: the report's file name and JSON. */
export async function downloadReport(): Promise<{ fileName: string; json: any }> {
  const { fileName, text } = await captureDownload(() =>
    fireEvent.click(within(reportDialog()).getByRole('button', { name: 'Download report' })),
  )
  return { fileName, json: JSON.parse(text) }
}

const asFiles = (exported: Exported[]) =>
  exported.map(({ fileName, text }) => new File([text], fileName))

/** On Your Studies: Open a file, picking these files. */
export function openFile(...exported: Exported[]) {
  const input = screen.getByLabelText('Study file')
  fireEvent.change(input, { target: { files: asFiles(exported) } })
}

/** On Your Studies: these files dropped on the list together. */
export function dropFile(...exported: Exported[]) {
  const files = asFiles(exported)
  const dataTransfer = { files, types: ['Files'], dropEffect: 'none' }
  const list = screen.getByRole('region', { name: 'Your Studies' })
  fireEvent.dragOver(list, { dataTransfer })
  fireEvent.drop(list, { dataTransfer })
}

/** Waits for an import's finished record: no intro or question, the timeline shown. */
export async function finished() {
  await waitFor(() => {
    expect(screen.queryByRole('region', { name: 'Import question' })).toBeNull()
    expect(screen.queryByRole('region', { name: 'A few questions before the replay' })).toBeNull()
    expect(screen.getByRole('slider', { name: 'Action' })).toBeInTheDocument()
  })
}

/** The note bar at the top of the board. */
export const noteBar = () => screen.getByRole('region', { name: 'Note' })

/** The note bar's strip: folds and unfolds it. */
export const noteStrip = () => noteBar().querySelector<HTMLButtonElement>('.note-strip')!

/** The note bar's text box, or null while it's folded. */
export const noteBox = () => within(noteBar()).queryByRole('textbox', { name: 'Note' })

/** Writes this as the node's note in the note bar, unfolding it first. */
export function writeNote(text: string) {
  if (!noteBox()) fireEvent.click(noteStrip())
  fireEvent.change(noteBox()!, { target: { value: text } })
}
