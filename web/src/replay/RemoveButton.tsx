// Removes the branch or set-up board shown (docs/adding-plays.md, "Removing a branch or a board"), after a
// question that says what goes with it.
import { useState } from 'react'
import { isSetUpBoard } from '../game/replay.ts'
import Dialog from './Dialog.tsx'
import { goesWith } from './removing.ts'
import type { Replay } from './replay.ts'

const count = (n: number, one: string, many = `${one}s`) =>
  n === 0 ? [] : [`${n} ${n === 1 ? one : many}`]

/** "2 plays, 1 goal and 1 note". */
const listed = (parts: string[]) =>
  parts.length < 2 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts.at(-1)}`

export default function RemoveButton({
  replay,
  branch,
  onRemove,
}: {
  replay: Replay
  /** The first node of the branch, or the board's. */
  branch: number
  onRemove(): void
}) {
  const [asking, setAsking] = useState(false)
  const what = isSetUpBoard(replay.record, branch) ? 'board' : 'branch'
  return (
    <>
      <button type="button" onClick={() => setAsking(true)}>
        Remove {what}
      </button>
      {asking && (
        <Question
          replay={replay}
          branch={branch}
          what={what}
          onRemove={onRemove}
          onClose={() => setAsking(false)}
        />
      )}
    </>
  )
}

function Question({
  replay,
  branch,
  what,
  onRemove,
  onClose,
}: {
  replay: Replay
  branch: number
  what: 'board' | 'branch'
  onRemove(): void
  onClose(): void
}) {
  const goes = goesWith(replay, branch)
  const parts = [
    ...(what === 'board' ? ['the cards placed on it'] : []),
    ...count(goes.plays, 'play'),
    ...count(goes.byHand, 'change by hand', 'changes by hand'),
    ...count(goes.actions, 'action'),
    ...count(goes.names, 'name given to an unknown card', 'names given to unknown cards'),
    ...count(goes.goals, 'goal'),
    ...count(goes.notes, 'note'),
  ]
  const boards =
    goes.boards === 0
      ? ''
      : goes.boards === 1
        ? ', the board set up from it too'
        : ', the boards set up from it too'
  const title = `Remove this ${what}?`
  return (
    <Dialog label={title} className="confirm" onClose={onClose}>
      <h2>{title}</h2>
      <p>What goes with it: {listed(parts)}. Undo can&apos;t bring it back.</p>
      <p>Everything else in this Replay stays{boards}.</p>
      <div className="paste-actions">
        <button type="button" onClick={onClose}>
          Cancel
        </button>
        <button
          type="button"
          className="danger"
          onClick={() => {
            onClose()
            onRemove()
          }}
        >
          Remove
        </button>
      </div>
    </Dialog>
  )
}
