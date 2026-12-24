// Where a goal runs from (`analysisFrom`): the position, whichever line of the record it is on and
// whether changes by hand led to it (docs/adding-plays.md, "Goals on a branch").
import { beforeAll, describe, expect, it } from 'vitest'
import { lineThrough } from '../game/replay.ts'
import { loadSolver, type GameRecord, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import conditions from '../../../solver/tests/fixtures/engine-conditions.json?raw'
import cardsJson from '../../public/data/cards.json?raw'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import { analysisCards } from '../game/analysis.ts'
import * as wasm from '../game/wasm/porylabs_solver.js'
import { analysisEntries, analysisFrom, goalRunSpec } from './goalJob.ts'
import type { NoteAt, ReplayGoal } from './replay.ts'

const game = JSON.parse(liveGame) as GameRecord
const db = new CardDb(JSON.parse(cardsJson) as CardData)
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

  it('after your turn ended: the odds of the same changes made just before it did', () => {
    const p = game.viewpoint as 0 | 1
    const end = 25
    expect(game.nodes[end].action).toMatchObject({ type: 'endTurn', player: p })
    const { hand, prizes, active } = solver.fold(game, end).players[p]
    type Step = (r: GameRecord, node: number) => GameRecord
    const move =
      (card: number, zone: 'hand' | 'discard'): Step =>
      (r, node) =>
        solver.moveByHand(r, node, { from: 'card', card }, { zone })
    const name: Step = (r, node) => solver.nameCard(r, node, prizes, 'PRE-21')
    /** The steps from this node on: the record and the last node. */
    const make = (from: number, steps: Step[]) => {
      let record = game
      let node = from
      for (const step of steps) {
        const { length } = record.nodes
        record = step(record, node)
        if (record.nodes.length > length) node = length
      }
      return { record, node }
    }
    const named = name(game, end)
    const prize = named.nodes[end].action.changes.flatMap((c) =>
      c.type === 'nameCard' ? [c.id] : [],
    )[0]
    const cases: Record<string, Step[]> = {
      'a move': [move(hand[0], 'discard')],
      'a name': [name],
      'a named prize to the hand': [name, move(prize, 'hand')],
      'a named prize to the discard pile': [name, move(prize, 'discard')],
      'a Special Condition': [
        (r, node) =>
          solver.addByHand(r, node, [
            { type: 'condition', pokemon: active!.stack[0], add: 'asleep' },
          ]),
      ],
    }
    const answers = (record: GameRecord, node: number) => {
      const at = from(record, node)
      const entries = analysisEntries(db, record, at.state, at.analyst)
      return ['PRE-21', 'DRI-10'].map((print) => {
        const goal: ReplayGoal = {
          id: 0,
          node,
          rows: [[{ part: 'inHand', key: `card:${db.cardOfPrint(print)!.id}`, atLeast: 1 }]],
          horizon: 'thisTurn',
        }
        const { job } = goalRunSpec(db, solver, at, entries, goal, analysisCards(db, record))!
        const { record: r, node: n, goal: g, horizon, cards, going, thinning } = job
        const answer = JSON.parse(wasm.line_tree(r, n, g, horizon, cards, going, thinning, 200_000))
        expect(answer.kind).toBe('answer')
        return [answer.answer.kind, answer.answer.odds]
      })
    }
    const wrong = Object.entries(cases).flatMap(([what, steps]) => {
      const after = make(end, steps)
      const before = make(end - 1, steps)
      const [a, b] = [answers(after.record, after.node), answers(before.record, before.node)]
      return JSON.stringify(a) === JSON.stringify(b) ? [] : [{ what, after: a, before: b }]
    })
    expect(wrong).toEqual([])
    const inHand = make(end, cases['a named prize to the hand'])
    expect(answers(inHand.record, inHand.node)[0][0]).toBe('alreadyTrue')
  }, 60_000)

  it('after Pokémon Checkup too', () => {
    const record = JSON.parse(conditions) as GameRecord
    // 17: Player 1 ends their turn; 18: Checkup.
    expect(from(record, 18)).toMatchObject({ node: 16, analyst: 0 })
    const pokemon = solver.fold(record, 18).players[0].active!.stack[0]
    const added = solver.addByHand(record, 18, [{ type: 'counters', pokemon, count: 1 }])
    const at = from(added, added.nodes.length - 1)
    expect(at.analyst).toBe(0)
    expect(lineThrough(at.record, at.node).slice(-2)[0]).toBe(16)
    const counters = (s: typeof at.state) => s!.players[0].active!.counters
    expect(counters(at.state)).toBe(counters(solver.fold(record, 16)) + 1)
  })

  it('nowhere, when a change made since needs what the end of the turn did', () => {
    // A card drawn as the turn ended, then discarded by hand.
    const nodes = [...game.nodes]
    const player = game.viewpoint as 0 | 1
    const draw = { type: 'draw' as const, player, cards: [{ id: 9000, card: 'PRE-21' }] }
    const { action } = nodes[yourEnd]
    nodes[yourEnd] = { ...nodes[yourEnd], action: { ...action, changes: [draw] } }
    const record = solver.moveByHand(
      { ...game, nodes: nodes.slice(0, yourEnd + 1) },
      yourEnd,
      { from: 'card', card: 9000 },
      { zone: 'discard' },
    )
    expect(from(record, yourEnd + 1)).toMatchObject({ analyst: null, unfit: true })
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
