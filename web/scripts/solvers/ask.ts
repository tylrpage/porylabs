// One question asked of one solver, as the page asks: the site's own call (`answerMessage`, its
// position and memory caps) and the forward search's. The WASM must be loaded.
import {
  answerMessage,
  MEMORY_CAP,
  POSITION_CAP,
  tooBigIfOutOfMemory,
} from '../../src/game/analysis.ts'
import type { Attempt } from '../../src/game/types/Attempt'
import type { ForwardResult } from '../../src/game/types/ForwardResult'
import type { Thinning } from '../../src/game/types/Thinning'
import * as wasm from '../../src/game/wasm/porylabs_solver.js'
import type { Answer } from './compare.ts'

export type Solver = 'site' | 'forward'

export interface Job {
  solver: Solver
  /** The record, as JSON. */
  record: string
  node: number | undefined
  /** A `Goal`, as JSON. */
  goal: string
  /** The card data, as JSON. */
  cards: string
  /** The site's solver's thinning. */
  thinning: Thinning
  /** When the forward search stops with the floor it has. */
  seconds: number
}

export function ask(job: Job): Answer {
  const started = performance.now()
  const seconds = () => (performance.now() - started) / 1000
  const none = (why: string): Answer => ({ why, seconds: seconds() })
  try {
    if (job.solver === 'site') {
      const attempt = JSON.parse(
        answerMessage({
          ...job,
          id: 0,
          horizon: 'thisTurn',
          max: POSITION_CAP,
          maxMemory: MEMORY_CAP,
        }),
      ) as Attempt
      if (attempt.kind === 'tooBig') return none('too big')
      if (attempt.kind === 'notAnsweredYet') return none('not answered yet')
      if (attempt.kind === 'failed') return none(`failed: ${attempt.message}`)
      const odds = attempt.answer.kind === 'alreadyTrue' ? 1 : attempt.answer.odds
      return { odds, whole: true, seconds: seconds() }
    }
    const json = tooBigIfOutOfMemory(
      () =>
        wasm.forward_search(
          job.record,
          job.node,
          job.goal,
          job.cards,
          undefined,
          () => seconds() > job.seconds,
        ),
      () => wasm.ran_out_of_memory(),
    )
    const found = JSON.parse(json) as ForwardResult | { kind: 'tooBig' }
    if (found.kind === 'tooBig') return none('out of memory')
    if (found.kind === 'alreadyTrue') return { odds: 1, whole: true, seconds: seconds() }
    const { odds, whole, toldApart } = found
    return { odds, whole, toldApart, seconds: seconds() }
  } catch (e) {
    return none(`failed: ${(e as Error).message ?? String(e)}`)
  }
}
