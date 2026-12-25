// Taking a branch or a set-up board out of a Replay (docs/adding-plays.md, "Removing a branch or a
// board"): what goes, and that every other position is the one it was, with its goals and notes.
import { beforeAll, describe, expect, it } from 'vitest'
import { lineThrough, parentOf } from '../game/replay.ts'
import { loadSolver, type GameRecord, type Solver, type State } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import { branchOf, goesAfter, goesWith, withoutAfter, withoutBranch } from './removing.ts'
import type { Replay, ReplayGoal } from './replay.ts'

const game = JSON.parse(liveGame) as GameRecord
const n = game.nodes.length
const you = game.viewpoint as 0 | 1
let solver: Solver

/** `record` with 10 damage on an Active Pokémon by hand after `node`: yours, or theirs when you have none. */
function hurt(record: GameRecord, node: number): GameRecord {
  const { players } = solver.fold(record, node)
  const pokemon = (players[you].active ?? players[1 - you].active)!.stack[0]
  return solver.addByHand(record, node, [{ type: 'counters', pokemon, count: 1 }])
}

const goalAt = (node: number | null, id: number): ReplayGoal => ({
  id,
  node,
  rows: [[{ part: 'inHand', key: `at ${node}`, atLeast: 1 }]],
  horizon: 'thisTurn',
})

// What the player added to the game, by node past its last:
//   0, 1, 2: a branch after action 20;  3, 4: a branch of its own, after 0
//   5: a board set up from action 20, 6 added after it;  7: a board set up from 1, on the branch
//   8: another branch after action 26;  9: past the end of the game;  10: a branch of the board's, after 5
//   11: a board set up from 8;  12: a board set up from 6, after the board at 5
let replay: Replay
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  solver = await loadSolver(bytes)
  let record = game
  for (const after of [19, n, n + 1, n, n + 3]) record = hurt(record, after)
  record = solver.setUpFrom(record, 19, you)
  record = hurt(record, n + 5)
  record = solver.setUpFrom(record, n + 1, you)
  for (const after of [25, n - 1, n + 5]) record = hurt(record, after)
  record = solver.setUpFrom(record, n + 8, you)
  record = solver.setUpFrom(record, n + 6, you)
  const at = [null, ...record.nodes.keys()]
  replay = {
    record,
    notes: at.map((node) => ({ node, text: `at ${node}` })),
    goals: at.map(goalAt),
  }
})

/** Every position of a Replay by the text of its note, which says where it was: its table, what you knew
 *  there, the way to it, its goals, and where it was set up from. */
function positions({ record, notes, goals }: Replay) {
  const said = new Map(notes.map((note) => [note.node, note.text]))
  const table = (state: State) => ({
    ...state,
    history: state.history.map((h) => said.get(h.node)),
  })
  return new Map(
    [...record.nodes.keys()].map((node) => {
      const way: (string | undefined)[] = []
      for (let up: number | null = node; up !== null; up = parentOf(record, up))
        way.push(said.get(up))
      const from = record.nodes[node].setUpFrom
      return [
        said.get(node),
        {
          table: table(solver.fold(record, node)),
          knew: solver.knowledge(record, node, you),
          way,
          goals: goals.filter((g) => g.node === node).map((g) => ({ rows: g.rows, id: g.id })),
          from: from === undefined ? undefined : said.get(from),
        },
      ]
    }),
  )
}

describe('removing a branch', () => {
  it.each([
    ['one in the middle of the record, with a branch of its own', 0, [0, 1, 2, 3, 4]],
    ['a branch of a branch', 3, [3, 4]],
    ['a set-up board, with what was added to it', 5, [5, 6, 10]],
    ['a board set up from a branch', 7, [7]],
    ['the last branch of the record', 8, [8]],
    ['a branch of a set-up board', 10, [10]],
  ])('%s: every other position is the one it was', (_, root, gone) => {
    const before = positions(replay)
    const out = withoutBranch(replay, n + root)
    for (const g of gone) before.delete(`at ${n + g}`)
    // A board set up from a position that went is still a board.
    for (const position of before.values())
      if (gone.some((g) => position.from === `at ${n + g}`)) position.from = undefined
    expect(positions(out)).toEqual(before)
    expect(out.notes).toHaveLength(replay.notes.length - gone.length)
    expect(out.goals).toHaveLength(replay.goals.length - gone.length)
    expect(out.goals[0].node).toBeNull()
    expect(solver.check(out.record)).toEqual([])
    // The game is the main line still, what was added past its end too.
    expect(lineThrough(out.record).slice(0, n)).toEqual(lineThrough(game))
    expect(lineThrough(out.record)).toHaveLength(n + 1)
  })
})

describe('taking off what was played on a set-up board', () => {
  it('the board stays, with its goals and notes, and so does every position on another line', () => {
    const before = positions(replay)
    const out = withoutAfter(replay, n + 5)
    // Two branches were played on it, and a board was set up from one of them.
    for (const g of [6, 10]) before.delete(`at ${n + g}`)
    before.get(`at ${n + 12}`)!.from = undefined
    expect(positions(out)).toEqual(before)
    expect(out.notes).toHaveLength(replay.notes.length - 2)
    expect(out.goals).toHaveLength(replay.goals.length - 2)
    expect(out.record.nodes[n + 5]).toEqual(replay.record.nodes[n + 5])
    expect(solver.check(out.record)).toEqual([])
    expect(solver.placedCards(out.record, n + 5)).not.toBeNull()
  })

  it('a board with nothing played on it leaves the Replay as it is', () => {
    expect(withoutAfter(replay, n + 7)).toBe(replay)
  })

  it('counts what every branch from it holds, and not the board’s own goals and notes', () => {
    expect(goesAfter(replay, n + 5)).toEqual({
      plays: 0,
      byHand: 2,
      actions: 0,
      names: 0,
      goals: 2,
      notes: 2,
      boards: 1,
    })
  })
})

describe('the branch a position is on', () => {
  it('is the one nearest to it; the game itself, what was added past its end and the start are on none', () => {
    const on = [null, 0, 19, n - 1].map((node) => branchOf(replay.record, node))
    expect(on).toEqual([null, null, null, null])
    const added = Array.from({ length: 13 }, (_, i) => branchOf(replay.record, n + i))
    expect(added.map((root) => root && root - n)).toEqual([
      0,
      0,
      0,
      3,
      3,
      5,
      5,
      7,
      8,
      null,
      10,
      11,
      12,
    ])
  })

  it('a record that starts with a board: the board is on none', () => {
    const nodes = [{ action: { type: 'setUp', player: 0, changes: [] } }]
    expect(branchOf({ nodes } as unknown as GameRecord, 0)).toBeNull()
  })
})

describe('what goes with a branch', () => {
  it('counts plays, not their actions, changes by hand, names, goals and notes', () => {
    const act = (type: string, more: object = {}) => ({ action: { type, changes: [] }, ...more })
    const name = { type: 'nameCard', id: 4, card: 'MEG-77' }
    const record = {
      nodes: [
        act('startTurn'),
        act('endTurn'),
        { parent: 0, action: { type: 'byHand', changes: [name] } },
        act('attack', { startsPlay: true }),
        act('knockOut'),
        act('endTurn'),
        act('endTurn', { startsPlay: true }),
        act('startTurn'),
        // A branch of its own, then a board set up from it, and a branch a file came with.
        act('byHand', { parent: 3 }),
        act('setUp', { parent: null, setUpFrom: 4 }),
        act('byHand'),
        act('playCard', { parent: 0 }),
        act('evolve'),
      ],
    } as unknown as GameRecord
    const at = (node: number | null) => ({ node, text: 'x' })
    const whole = {
      record,
      notes: [at(null), at(1), at(4), at(8), at(9)],
      goals: [goalAt(2, 0), goalAt(10, 1)],
    }
    const none = { plays: 0, byHand: 0, actions: 0, names: 0, goals: 0, notes: 0, boards: 0 }
    expect(goesWith(whole, 2)).toEqual({
      ...none,
      plays: 2,
      byHand: 2,
      names: 1,
      goals: 1,
      notes: 2,
      boards: 1,
    })
    expect(goesWith(whole, 9)).toEqual({ ...none, byHand: 1, goals: 1, notes: 1 })
    expect(goesWith(whole, 11)).toEqual({ ...none, actions: 2 })
  })
})
