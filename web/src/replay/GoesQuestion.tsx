// Asks before positions of a Replay are deleted (docs/adding-plays.md, "Removing a branch or a board" and
// "By hand"), saying what goes with them.
import Dialog from './Dialog.tsx'
import type { GoesWith } from './removing.ts'

const count = (n: number, one: string, many = `${one}s`) =>
  n === 0 ? [] : [`${n} ${n === 1 ? one : many}`]

/** "2 plays, 1 goal and 1 note". */
const listed = (parts: string[]) =>
  parts.length < 2 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts.at(-1)}`

/** `title` and `yes`: what is about to be done, as a question and as its button. `also`: what goes besides
 *  what `goes` counts. */
export default function GoesQuestion({
  title,
  yes,
  also = [],
  goes,
  onYes,
  onClose,
}: {
  title: string
  yes: string
  also?: string[]
  goes: GoesWith
  onYes(): void
  onClose(): void
}) {
  const parts = [
    ...also,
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
            onYes()
          }}
        >
          {yes}
        </button>
      </div>
    </Dialog>
  )
}
