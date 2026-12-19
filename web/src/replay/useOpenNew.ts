import { useNavigate } from 'react-router'
import type { CardDb } from '../cards/db.ts'
import type { Solver } from '../game/solver.ts'
import type { Session } from './session.ts'
import { newSavedReplay, saveNewReplay } from './replays.ts'
import { mainsName, mainsPictures, sessionMains } from './replayName.ts'

/** Opens `session` as a new Saved Replay at `/replay/<id>`: a new history entry, or in this
 *  page's place with `replace`. One the storage refuses opens unsaved and says so there. */
export function useOpenNew(db: CardDb, solver: Solver, replace = false) {
  const navigate = useNavigate()
  return (session: Session) => {
    const mains = sessionMains(solver, db, session)
    const saved = {
      ...newSavedReplay(session, mainsName(mains, new Date())),
      pictures: mainsPictures(mains),
    }
    void saveNewReplay(saved).then(() => navigate(`/replay/${saved.id}`, { replace }))
  }
}
