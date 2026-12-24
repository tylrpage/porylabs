// Dev only (docs/replay-viewer.md, "The forward search, dev only"): which solver a goal is asked of.
import type { ForwardCap } from '../game/forward.ts'
import type { GoalHorizon } from './replay.ts'

/** Which solver a goal is asked of, and the forward search's cap (kept while it's off). */
export interface SolverChoice {
  solver: 'site' | 'forward'
  seconds: number
  noCap: boolean
}

export const SITE_SOLVER: SolverChoice = { solver: 'site', seconds: 20, noCap: false }

/** The forward search's cap for a goal of this horizon, or undefined: the site's solver. The
 *  forward search answers this turn's goals only. */
export function forwardCap(choice: SolverChoice, horizon: GoalHorizon): ForwardCap | undefined {
  if (choice.solver === 'site' || horizon !== 'thisTurn') return undefined
  return { seconds: choice.noCap ? null : choice.seconds }
}
