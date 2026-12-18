// Why a Saved Study couldn't be saved, said where it happened.
import { STORAGE_FULL, type SaveResult } from './studies.ts'

export default function SaveProblem({ result }: { result: SaveResult }) {
  return (
    <p className="problem error" role="alert">
      {result === 'full'
        ? STORAGE_FULL
        : "Couldn't save: this browser isn't keeping data for porytools (a private window, or site data blocked)."}
    </p>
  )
}
