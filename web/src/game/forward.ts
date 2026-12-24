// The forward search (docs/forward-search.md) as the page runs it, dev only, to compare it with
// the site's solver until the switch (ADR 0017). It answers this turn's goals only, and what it
// has found so far is always a floor ("at least"): the cap, Cancel and running out of memory all
// keep it.
import type { OddsJob } from './analysis.ts'
import type { ForwardResult } from './types/ForwardResult'
import * as wasm from './wasm/porylabs_solver.js'

/** When a forward search stops with what it has: after so many seconds (null: no cap). */
export interface ForwardCap {
  seconds: number | null
}

/** The best odds found when a pass finished, and the positions searched by then. */
export interface Floor {
  odds: number
  positions: number
}

export type ForwardAnswer = ForwardResult | { kind: 'outOfMemory' }

/** The forward search's answer to a job, with the WASM loaded. `onFloor` hears each pass as it
 *  finishes; `clock` reads the time in ms. */
export function answerForward(
  job: OddsJob,
  { seconds }: ForwardCap,
  onFloor: (floor: Floor) => void,
  clock: () => number = () => performance.now(),
): ForwardAnswer {
  if (job.horizon !== 'thisTurn')
    throw new Error("The forward search answers this turn's goals only")
  const started = clock()
  return orOutOfMemory<ForwardAnswer>(
    () =>
      JSON.parse(
        wasm.forward_search(
          job.record,
          job.node,
          job.goal,
          job.cards,
          job.going,
          seconds === null ? undefined : () => clock() - started > seconds * 1000,
          (odds: number, positions: number) => onFloor({ odds, positions }),
        ),
      ) as ForwardResult,
    () => wasm.ran_out_of_memory(),
    () => ({ kind: 'outOfMemory' }),
  )
}

/** `run`'s answer, or `out`'s when it throws because an allocation failed (`ranOut`). Any other
 *  error is thrown on. */
export function orOutOfMemory<T>(run: () => T, ranOut: () => boolean, out: () => T): T {
  try {
    return run()
  } catch (e) {
    if (!ranOut()) throw e
    return out()
  }
}
