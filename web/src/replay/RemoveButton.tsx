// Removes the branch or set-up board shown (docs/adding-plays.md, "Removing a branch or a board"), after a
// question that says what goes with it.
import { useState } from 'react'
import { isSetUpBoard } from '../game/replay.ts'
import GoesQuestion from './GoesQuestion.tsx'
import { goesWith } from './removing.ts'
import type { Replay } from './replay.ts'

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
        <GoesQuestion
          title={`Remove this ${what}?`}
          yes="Remove"
          also={what === 'board' ? ['the cards placed on it'] : []}
          goes={goesWith(replay, branch)}
          onYes={onRemove}
          onClose={() => setAsking(false)}
        />
      )}
    </>
  )
}
