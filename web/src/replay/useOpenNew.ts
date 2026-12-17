import { useState } from 'react'
import { useNavigate } from 'react-router'
import type { CardDb } from '../cards/db.ts'
import type { Solver } from '../game/solver.ts'
import type { Session } from './session.ts'
import { newSavedStudy, saveStudy, type SaveResult } from './studies.ts'
import { sessionName } from './studyName.ts'

/** Opens `session` as a new Saved Study at `/replay/<id>`: a new history entry, or in this
 *  page's place with `replace`. `failed` says why it couldn't be saved. */
export function useOpenNew(db: CardDb, solver: Solver, replace = false) {
  const navigate = useNavigate()
  const [failed, setFailed] = useState<SaveResult | null>(null)
  const open = (session: Session) => {
    const saved = newSavedStudy(session, sessionName(solver, db, session, new Date()))
    void saveStudy(saved).then((result) =>
      result === 'saved' ? navigate(`/replay/${saved.id}`, { replace }) : setFailed(result),
    )
  }
  return { open, failed }
}
