// Why a Saved Replay couldn't be saved, said where it happened. A new Replay the storage
// refused (`unsaved`) says it opened unsaved, what that means, and that Export keeps a copy.
import { STORAGE_FULL, UNSAVED_FULL, UNSAVED_UNAVAILABLE, type SaveResult } from './replays.ts'

export default function SaveProblem({
  result,
  unsaved = false,
}: {
  result: Exclude<SaveResult, 'saved'>
  unsaved?: boolean
}) {
  return (
    <p className="problem error" role="alert">
      {unsaved
        ? result === 'full'
          ? UNSAVED_FULL
          : UNSAVED_UNAVAILABLE
        : result === 'full'
          ? STORAGE_FULL
          : "Couldn't save: this browser isn't keeping data for porylabs (a private window, or site data blocked)."}
    </p>
  )
}
