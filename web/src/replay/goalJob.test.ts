// Where a goal runs from (`analysisFrom`): the position, whichever line of the record it is on and
// whether changes by hand led to it, and nowhere once your turn has ended (docs/adding-plays.md, "Goals on a branch").
import { beforeAll, describe, expect, it } from 'vitest'
import { lineThrough } from '../game/replay.ts'
import { loadSolver, type GameRecord, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import conditions from '../../../solver/tests/fixtures/engine-conditions.json?raw'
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
function damaged(node: number, times = 1, record = game): { record: GameRecord; node: number } {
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

  it('from the end of your turn to the start of your next: nowhere', () => {
    const player = game.viewpoint as 0 | 1
    const next = game.nodes.findIndex(
      ({ action }, n) => n > yourEnd && action.type === 'startTurn' && action.player === player,
    )
    const line = game.nodes.map((_, n) => n)
    const asked = line.slice(yourEnd - 1, next + 1).filter((n) => from(game, n).analyst !== null)
    expect(asked).toEqual([yourEnd - 1, next])
    expect(from(game, yourEnd)).toMatchObject({ node: yourEnd, turnEnded: true })
    expect(from(game, next)).toMatchObject({ analyst: player, turnEnded: false })
  })

  it('after changes by hand and names since your turn ended: nowhere, on a branch too', () => {
    const player = game.viewpoint as 0 | 1
    const ended = game.nodes.slice(0, yourEnd + 1)
    const { prizes } = solver.fold(game, yourEnd).players[player]
    const named = solver.nameCard(game, yourEnd, prizes, 'PRE-21')
    const cases = {
      'a branch': damaged(yourEnd),
      'two changes': damaged(yourEnd, 2),
      'the end of the line': damaged(yourEnd, 1, { ...game, nodes: ended }),
      'a name': { record: named, node: yourEnd },
    }
    const wrong = Object.entries(cases).flatMap(([what, { record, node }]) => {
      const at = from(record, node)
      const off = at.analyst === null && at.turnEnded && at.node === node && at.record === record
      return off ? [] : [{ what, node: at.node, analyst: at.analyst }]
    })
    expect(wrong).toEqual([])
  })

  it('after Pokémon Checkup and a change by hand since: nowhere, until the next turn starts', () => {
    const record = JSON.parse(conditions) as GameRecord
    // 17: Player 1 ends their turn; 18: Checkup; 19: Player 2's turn starts.
    expect([17, 18, 19].map((n) => record.nodes[n].action.type)).toEqual([
      'endTurn',
      'checkup',
      'startTurn',
    ])
    expect([16, 17, 18, 19].map((n) => from(record, n).analyst)).toEqual([0, null, null, 1])
    const pokemon = solver.fold(record, 18).players[0].active!.stack[0]
    const added = solver.addByHand(record, 18, [{ type: 'counters', pokemon, count: 1 }])
    expect(from(added, added.nodes.length - 1).analyst).toBeNull()
  })

  it('on a board set up from a position after the end: there, its turn starts afresh', () => {
    const record = solver.setUpFrom(game, yourEnd, game.viewpoint as 0 | 1)
    expect(from(record, record.nodes.length - 1)).toMatchObject({
      analyst: game.viewpoint,
      turnEnded: false,
    })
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
