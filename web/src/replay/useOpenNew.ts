import { useNavigate } from 'react-router'
import type { CardDb } from '../cards/db.ts'
import type { Solver } from '../game/solver.ts'
import type { Session } from './session.ts'
import { newSavedStudy, saveNewStudy } from './studies.ts'
import { mainsName, mainsPictures, sessionMains } from './studyName.ts'

/** Opens `session` as a new Saved Study at `/replay/<id>`: a new history entry, or in this
 *  page's place with `replace`. One the storage refuses opens unsaved and says so there. */
export function useOpenNew(db: CardDb, solver: Solver, replace = false) {
  const navigate = useNavigate()
  return (session: Session) => {
    const mains = sessionMains(solver, db, session)
    const saved = {
      ...newSavedStudy(session, mainsName(mains, new Date())),
      pictures: mainsPictures(mains),
    }
    void saveNewStudy(saved).then(() => navigate(`/replay/${saved.id}`, { replace }))
  }
}
