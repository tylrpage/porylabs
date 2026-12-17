import { useEffect, useState } from 'react'
import { loadSolver, type Solver } from '../game/solver.ts'

export type SolverState =
  { status: 'loading' } | { status: 'ready'; solver: Solver } | { status: 'error'; message: string }

/** The WASM solver, loaded once and shared. */
export function useSolver(): SolverState {
  const [state, setState] = useState<SolverState>({ status: 'loading' })
  useEffect(() => {
    let live = true
    loadSolver().then(
      (solver) => live && setState({ status: 'ready', solver }),
      (e: unknown) => live && setState({ status: 'error', message: (e as Error).message }),
    )
    return () => {
      live = false
    }
  }, [])
  return state
}
