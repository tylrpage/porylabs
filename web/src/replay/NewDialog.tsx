// New (docs/replay-viewer.md, "Getting in and out (M6.3)"): one dialog, the same from Your
// Replays and from an open Replay's File menu. Whatever it makes or opens is a new Saved Replay,
// opened at its own address; the Replay that was open stays saved.
import type { CardDb } from '../cards/db.ts'
import { useCardDb } from '../cards/useCardDb.ts'
import type { Solver } from '../game/solver.ts'
import Dialog from './Dialog.tsx'
import ImportStart from './ImportStart.tsx'
import { useOpenNew } from './useOpenNew.ts'
import { useSolver } from './useSolver.ts'
import './replay.css'

export default function NewDialog({ onClose }: { onClose(): void }) {
  const cards = useCardDb()
  const solver = useSolver()
  const failed = cards.status === 'error' ? cards : solver.status === 'error' ? solver : null
  return (
    <Dialog label="New" className="new-replay" onClose={onClose}>
      <h2>New</h2>
      {failed ? (
        <p className="problem error">{failed.message}</p>
      ) : cards.status === 'ready' && solver.status === 'ready' ? (
        <NewOptions db={cards.db} solver={solver.solver} />
      ) : (
        <p className="muted">Loading…</p>
      )}
    </Dialog>
  )
}

function NewOptions({ db, solver }: { db: CardDb; solver: Solver }) {
  const open = useOpenNew(db, solver)
  return <ImportStart db={db} solver={solver} onOpen={open} />
}
