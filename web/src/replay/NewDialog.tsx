// New (docs/replay-viewer.md, "Getting in and out (M6.3)"): one dialog, the same from Your
// Studies and from an open Study's File menu. Whatever it makes or opens is a new Saved Study,
// opened at its own address; the Study that was open stays saved.
import type { CardDb } from '../cards/db.ts'
import { useCardDb } from '../cards/useCardDb.ts'
import type { Solver } from '../game/solver.ts'
import Dialog from './Dialog.tsx'
import ImportStart from './ImportStart.tsx'
import { STORAGE_FULL, type SaveResult } from './studies.ts'
import { useOpenNew } from './useOpenNew.ts'
import { useSolver } from './useSolver.ts'
import './replay.css'

export function SaveProblem({ result }: { result: SaveResult }) {
  return (
    <p className="problem error" role="alert">
      {result === 'full'
        ? STORAGE_FULL
        : "Couldn't save: this browser isn't keeping data for porytools (a private window, or site data blocked)."}
    </p>
  )
}

export default function NewDialog({ onClose }: { onClose(): void }) {
  const cards = useCardDb()
  const solver = useSolver()
  const failed = cards.status === 'error' ? cards : solver.status === 'error' ? solver : null
  return (
    <Dialog label="New" className="new-study" onClose={onClose}>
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
  const { open, failed } = useOpenNew(db, solver)
  return (
    <>
      {failed && <SaveProblem result={failed} />}
      <ImportStart db={db} solver={solver} onOpen={open} />
    </>
  )
}
