// @vitest-environment node
// The repro script on a report: it reproduces the open goal by default, `--goal` another.
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { OddsJob } from '../../src/game/analysis.ts'
import { loadSolver, type GameRecord, type Solver } from '../../src/game/solver.ts'
import { pickGoal, reportJob, type Report } from './reportJob.ts'

const read = (path: string) => readFileSync(new URL(path, import.meta.url))
const db = new CardDb(JSON.parse(read('../../public/data/cards.json').toString()) as CardData)
const record = JSON.parse(
  read('../../../solver/tests/fixtures/solver-tiny-deck.json').toString(),
) as GameRecord
let solver: Solver
beforeAll(async () => {
  solver = await loadSolver(read('../../src/game/wasm/porylabs_solver_bg.wasm'))
})

const goal = (key: string): Report['goals'][number] => ({
  goal: {
    node: 9,
    rows: [[{ part: 'inHand', key, atLeast: 1 }]],
    horizon: 'thisTurn',
    thinning: 'noSearches',
  },
  goalText: '',
  run: 'notRun',
  answer: null,
})

/** A version 2 report at node 9 with two goals there, the second open. */
const report: Report = {
  format: 'porylabs-report',
  version: 2,
  kind: 'bug',
  text: '',
  node: 9,
  turn: "Player 1's turn 1",
  goals: [goal('card:MEG-72'), goal('card:ASC-112')],
  open: 1,
  record,
}

describe('the repro script on a report', () => {
  it("builds the open goal's job by default, and --goal's when given", () => {
    expect(pickGoal(report, undefined)).toBe(2)
    expect(pickGoal(report, 1)).toBe(1)
    const open = reportJob(db, solver, report, 2) as OddsJob
    const first = reportJob(db, solver, report, 1) as OddsJob
    expect(typeof open).toBe('object')
    expect(open.goal).toContain('MEG-76')
    expect(open.goal).not.toContain('MEG-72')
    expect(first.goal).toContain('MEG-72')
    expect(open.node).toBe(9)
  })

  it('builds the job of a goal on a branch', () => {
    const [first, second] = solver.fold(record, 9).players[0].hand
    // The first move goes on with the game, the second leaves it at the same action.
    const discard = (r: GameRecord, card: number) =>
      solver.moveByHand(r, 9, { from: 'card', card }, { zone: 'discard' })
    const branched = discard(discard(record, first), second)
    const node = branched.nodes.length - 1
    const onBranch = goal('card:MEG-72')
    onBranch.goal.node = node
    const job = reportJob(
      db,
      solver,
      { ...report, record: branched, goals: [onBranch], open: 0 },
      1,
    ) as OddsJob
    expect(job.node).toBe(node)
  })

  it('says why a goal set after the turn ended has no job', () => {
    const ended = JSON.parse(
      read('../../../solver/tests/fixtures/engine-conditions.json').toString(),
    ) as GameRecord
    // 17: Player 1 ends their turn; 18: Pokémon Checkup.
    const late = goal('card:MEG-72')
    late.goal.node = 18
    const job = reportJob(db, solver, { ...report, record: ended, goals: [late], open: 0 }, 1)
    expect(job).toMatch(/node 18.*after the turn had ended/)
  })

  it('with no goal open: the only goal, else asks for --goal', () => {
    expect(pickGoal({ ...report, open: null, goals: [goal('card:ASC-112')] }, undefined)).toBe(1)
    expect(pickGoal({ ...report, open: null }, undefined)).toMatch(/--goal/)
    expect(pickGoal({ ...report, open: null, goals: [] }, undefined)).toMatch(/no goals/)
  })

  it('reads a version 1 report: its first goal', () => {
    const { open: _open, kind: _kind, ...v1 } = report
    expect(pickGoal({ ...v1, version: 1 }, undefined)).toBe(1)
  })

  it('refuses another format, version or a goal it lacks', () => {
    expect(pickGoal({ ...report, version: 3 }, undefined)).toMatch(/version 3/)
    expect(pickGoal({ ...report, format: 'x' }, undefined)).toMatch(/Not a porylabs report/)
    expect(pickGoal(report, 3)).toMatch(/no goal 3/)
  })
})
