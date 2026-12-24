// The repro script's job (`repro.ts`): which goal of a report to reproduce, and the job the
// Replay page sends the solver for it, built with the page's own code (`src/replay/goalJob.ts`).
import type { CardDb } from '../../src/cards/db.ts'
import { analysisCards, type OddsJob } from '../../src/game/analysis.ts'
import { lineThrough } from '../../src/game/replay.ts'
import type { GameRecord, Solver, State } from '../../src/game/solver.ts'
import { analysisEntries, analysisFrom, goalRunSpec } from '../../src/replay/goalJob.ts'
import type { ReportedSolver, ReportKind, ReportRun } from '../../src/replay/report.ts'
import type { ReplayGoal } from '../../src/replay/replay.ts'

/** A report, as `reportJson` writes it (the parts this script reads). Version 1 had no kind,
 *  no open goal and no run, and held only the goals ticked. */
export interface Report {
  format: string
  version: number
  kind?: ReportKind
  text: string
  node?: number | null
  turn?: string
  goals: {
    goal: Omit<ReplayGoal, 'id' | 'note'>
    goalText: string
    run?: ReportRun
    answer: { odds: number; line: string[] } | null
    error?: string
    /** The solver section (docs/solver.md, "The report's solver section"). */
    solver?: ReportedSolver
  }[]
  /** Which goal was open (its index in `goals`), or null. */
  open?: number | null
  /** The game, where the report was made on a board. */
  record?: GameRecord
}

/** The goal to reproduce, from 1: `--goal`'s, else the open one, else the only one. */
export function pickGoal(report: Report, goalFlag: number | undefined): number | string {
  if (report.format !== 'porylabs-report' && report.format !== 'porytools-report')
    return `Not a porylabs report: ${report.format}`
  if (report.version !== 1 && report.version !== 2)
    return `Report version ${report.version}: this script reads versions 1 and 2`
  const count = report.goals.length
  if (goalFlag !== undefined)
    return report.goals[goalFlag - 1]
      ? goalFlag
      : `The report has ${count} goals: no goal ${goalFlag}`
  if (report.open !== undefined && report.open !== null) return report.open + 1
  if (count === 0) return 'The report has no goals'
  if (count === 1 || report.version === 1) return 1
  return `No goal was open: pick one of the report's ${count} goals with --goal <n>`
}

/** The job the page sends the solver for the report's nth goal (from 1), or why it can't. */
export function reportJob(
  db: CardDb,
  solver: Solver,
  report: Report,
  goalNumber: number,
): OddsJob | string {
  const reported = report.goals[goalNumber - 1]
  const { record } = report
  if (!record || report.turn === undefined)
    return 'The report has no game (made at an import intro): read its import part by hand'
  // The line through the goal's node and its states, as the page folds them.
  const line = lineThrough(record, reported.goal.node ?? undefined)
  const states: State[] = [solver.fold({ ...record, nodes: [] })]
  for (const node of line) states.push(solver.fold(record, node))
  const goal: ReplayGoal = { ...reported.goal, id: 0 }
  const from = analysisFrom(solver, record, line, states, goal.node)
  if (from.turnEnded)
    return (
      `The goal is at node ${goal.node}, after the turn had ended, where no goal is asked any more. ` +
      'An older report ran it from just before the end, with the changes by hand made since'
    )
  const entries = analysisEntries(db, record, from.state, from.analyst)
  const spec = goalRunSpec(db, solver, from, entries, goal, analysisCards(db, record))
  return (
    spec?.job ?? `The goal doesn't run at node ${goal.node} (no analyst there, or not available)`
  )
}
