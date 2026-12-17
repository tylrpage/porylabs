// For the replay page tests: the one place they open /replay and touch what it saved in this
// browser. A test seeds its Study or import here, opens the page here and reads back what the
// page saved here, never through browser storage itself, so moving where Studies are kept
// changes only this file.
import { render } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import App from '../App.tsx'
import type { GameRecord } from '../game/solver.ts'
import type { Session } from '../replay/session.ts'
import type { Study, StudyGoal, StudyNote } from '../replay/study.ts'

const SESSION_KEY = 'porytools.replay.session'

/** Forgets everything saved in this browser: the open Study or import and the page's other
 *  saved choices (decklist, tab). */
export function forgetSaved() {
  localStorage.clear()
}

/** A Study as saved, possibly from before notes or goals. */
export interface SeedStudy {
  record: GameRecord
  notes?: StudyNote[]
  goals?: StudyGoal[]
}

/** Saves this Study as the one the next open of /replay shows. */
export function seedStudy(study: SeedStudy) {
  localStorage.setItem(SESSION_KEY, JSON.stringify({ kind: 'study', study }))
}

/** Saves this import (as the page saved it, or a changed copy) as the one the next open of
 *  /replay shows. */
export function seedImport(session: Extract<Session, { kind: 'import' }>) {
  localStorage.setItem(SESSION_KEY, JSON.stringify(session))
}

/** What the page has saved as open, as saved (no migration), or null when nothing is. */
export function savedSession(): any {
  const saved = localStorage.getItem(SESSION_KEY)
  return saved === null ? null : JSON.parse(saved)
}

/** The Study the page has saved as open. */
export function savedStudy(): Study {
  const saved = savedSession()
  if (saved?.kind !== 'study') throw new Error('No Study is saved')
  return saved.study as Study
}

/** Opens the app at this path (/replay by default), as a visit would. */
export function openReplay(path = '/replay') {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  )
}
