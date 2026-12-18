// Why a Saved Study couldn't be saved, said where it happened. A new Study the storage
// refused (`unsaved`) says it opened unsaved, what that means, and that Export keeps a copy.
import { STORAGE_FULL, UNSAVED_FULL, UNSAVED_UNAVAILABLE, type SaveResult } from './studies.ts'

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
          : "Couldn't save: this browser isn't keeping data for porytools (a private window, or site data blocked)."}
    </p>
  )
}
