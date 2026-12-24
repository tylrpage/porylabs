// Where a goal runs from (`analysisFrom`): the position, whichever line of the record it is on and
// whether changes by hand led to it (docs/adding-plays.md, "Goals on a branch").
import { beforeAll, describe, expect, it } from 'vitest'
import { lineThrough } from '../game/replay.ts'
import { loadSolver, type GameRecord, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import { analysisFrom } from './goalJob.ts'
import type { NoteAt } from './replay.ts'

const game = JSON.parse(liveGame) as GameRecord
let solver: Solver
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  solver = await loadSolver(bytes)
})

function from(record: GameRecord, node: NoteAt) {
  const line = lineThrough(record, node ?? undefined)
  const states = [undefined, ...line].map((n, i) =>
    i === 0 ? solver.fold({ ...record, nodes: [] }) : solver.fold(record, n),
  )
  return analysisFrom(solver, record, line, states, node)
}

/** 10 damage on your Active by hand after `node`, `times` over: a branch, and its last node. */
function damaged(node: number, times = 1): { record: GameRecord; node: number } {
  let record = game
  let at = node
  for (let i = 0; i < times; i++) {
    const pokemon = solver.fold(record, at).players[game.viewpoint as 0 | 1].active!.stack[0]
    record = solver.addByHand(record, at, [{ type: 'counters', pokemon, count: 1 }])
    at = record.nodes.length - 1
  }
  return { record, node: at }
}

const yourEnd = game.nodes.findIndex(
  ({ action }) => action.type === 'endTurn' && action.player === game.viewpoint,
)

describe('where a goal runs from', () => {
  it('on a branch: its own position', () => {
    const { record, node } = damaged(yourEnd - 1)
    const at = from(record, node)
    expect(at.record).toBe(record)
    expect(at.node).toBe(node)
    expect(at.analyst).toBe(game.viewpoint)
  })

  it('after your turn ended: just before it did, with the changes by hand made since', () => {
    const plain = from(game, yourEnd)
    expect(plain.node).toBe(yourEnd - 1)
    const { record, node } = damaged(yourEnd, 2)
    const at = from(record, node)
    expect(at.analyst).toBe(game.viewpoint)
    const line = lineThrough(at.record, at.node).slice(0, -2)
    expect(line.at(-1)).toBe(yourEnd - 1)
    expect(line).not.toContain(yourEnd)
    const counters = (r: GameRecord, n: number) =>
      solver.fold(r, n).players[game.viewpoint as 0 | 1].active!.counters
    expect(counters(at.record, at.node!)).toBe(counters(game, yourEnd - 1) + 2)
    expect(at.state).toEqual(solver.fold(at.record, at.node))
    // The Replay's own record is as it was.
    expect(record.nodes).toHaveLength(game.nodes.length + 2)
  })

  it('in the setup: going first or second as the line through the position says', () => {
    expect(from(game, null).setup?.going).toBe('first')
    // A branch off the start, before anyone chose.
    const record = solver.moveByHand(
      game,
      undefined,
      { from: 'deck', player: game.viewpoint as 0 | 1, print: undefined },
      { zone: 'hand' },
    )
    const branch = record.nodes.length - 1
    expect(from(record, branch).setup).toEqual({ going: null })
    expect(from(record, null).setup?.going).toBe('first')
  })
})
