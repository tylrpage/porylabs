// A report (docs/replay-viewer.md, "Report (M6.3)"): the one versioned JSON every Report
// dialog downloads. It holds what the dialog says it attaches and nothing else: the player's
// text, the node they're on and its game, the import's log (anonymized), deck and answers when
// it's an import, and each goal they ticked with its result. The `analysis-report` skill and
// the repro script (`web/scripts/repro/repro.ts`) read a goal's part.
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import type { GameRecord, Solver } from '../game/solver.ts'
import type { Out } from '../game/types/Out.ts'
import type { Skip } from '../game/types/Skip.ts'
import type { SolverReport } from '../game/types/SolverReport.ts'
import { lineSentences } from './lineTree.ts'
import { anonymizer, type Session } from './session.ts'
import { thinningOf, type StudyGoal } from './study.ts'
import type { GoalRun } from './useGoalRuns.ts'

export const REPORT_FORMAT = 'porytools-report'
export const REPORT_VERSION = 1

type Import = Extract<Session, { kind: 'import' }>

/** A ticked goal: the goal, and its run's result as the card showed it. */
export interface ReportGoal {
  goal: StudyGoal
  /** The goal and its horizon in words. */
  goalText: string
  /** The answer's odds and line as log sentences; null for "Too big for now" or an error. */
  answer: { odds: number; line: string[] } | null
  /** The run's error message, when it failed. */
  error?: string
  /** The outs by card name. */
  outs: string[]
  /** Cards with a card file whose effect no line rule classifies. */
  notConsidered: string[]
  /** Lines dropped because a step was refused (ADR 0007): card, step and reason. */
  skipped: Skip[]
  /** The solver section (docs/solver.md, "The report's solver section"): an answer's draws,
   *  each group and its source; an error's harmless stack and NotExact. None: too big. */
  solver?: SolverReport
}

/** An import's part: where it was, why it stopped, and what the player gave it. */
export interface ReportImport {
  /** Where the import was ("At question 3: …"), as the player saw it: the report replaces
   *  the usernames here and in the stop as in the log. */
  where: string
  /** Where the import stopped, if it did. */
  stop: { line: number; text: string; message: string } | null
  /** The log as pasted: the report carries it anonymized. */
  log: string
  deck: string
  prizes: Import['prizes']
  played: Import['played']
  answers: Import['answers']
}

/** What a report is written from. */
export interface ReportInput {
  /** The player's text. */
  text: string
  /** The node they're on (null: the start of a new game), its turn as the UI says it, and
   *  the game; none where no board shows (an import's intro). */
  at?: { node: number | null; turn: string; record: GameRecord }
  import?: ReportImport
  /** The goals ticked. */
  goals: ReportGoal[]
  /** The site's version. */
  site: string
  /** The card-support data version. */
  cardSupport: string
}

/** The report as JSON text. A goal is kept as the Study stores it, without its id (a
 *  page-local number) and its note (the player's, not about the line), and with its thinning
 *  level always written: the run was made at it. */
export function reportJson(input: ReportInput): string {
  const imp = input.import
  const anonymous = anonymizer(imp?.log ?? '')
  return JSON.stringify(
    {
      format: REPORT_FORMAT,
      version: REPORT_VERSION,
      text: input.text,
      ...(input.at && { node: input.at.node, turn: input.at.turn }),
      goals: input.goals.map(goalJson),
      ...(imp && {
        import: {
          where: anonymous(imp.where),
          stop: imp.stop && {
            line: imp.stop.line,
            text: anonymous(imp.stop.text),
            message: anonymous(imp.stop.message),
          },
          log: anonymous(imp.log),
          deck: imp.deck,
          prizes: imp.prizes,
          played: imp.played,
          answers: imp.answers,
        },
      }),
      ...(input.at && { record: input.at.record }),
      site: input.site,
      cardSupport: input.cardSupport,
    },
    null,
    1,
  )
}

function goalJson(part: ReportGoal) {
  const { id: _id, note: _note, ...stored } = part.goal
  return {
    goal: { ...stored, thinning: thinningOf(stored) },
    goalText: part.goalText,
    answer: part.answer,
    ...(part.error !== undefined && { error: part.error }),
    outs: part.outs,
    notConsidered: part.notConsidered,
    skipped: part.skipped,
    ...(part.solver !== undefined && { solver: reportedSolver(part.solver) }),
  }
}

/** `porytools-report-<date>.json`, the date local (2026-12-17). */
export function reportFileName(now: Date): string {
  const two = (n: number) => String(n).padStart(2, '0')
  return `porytools-report-${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}.json`
}

/** A goal card's part of a report, from its run as the card shows it. `db` (with support)
 *  names the line's cards; without it the line is left empty. */
export function goalReport({
  goal,
  goalText,
  run,
  db,
  solver,
}: {
  goal: StudyGoal
  goalText: string
  run: GoalRun | undefined
  db: CardDb | null
  solver: Solver
}): ReportGoal {
  const status = run?.status
  const part: ReportGoal = {
    goal,
    goalText,
    answer: null,
    outs: [],
    notConsidered: [],
    skipped: [],
  }
  if (status?.kind === 'failed')
    return { ...part, error: status.message, ...(status.solver && { solver: status.solver }) }
  if (status?.kind === 'tooBig') return { ...part, ...(status.solver && { solver: status.solver }) }
  if (status?.kind !== 'done') return part
  const a = status.answer
  if (a.kind === 'alreadyTrue') return { ...part, answer: { odds: 1, line: [] } }
  const cardOf = (print: string) => run?.cards.find((c) => c.prints.includes(print))
  return {
    ...part,
    answer: { odds: a.odds, line: db && 'tree' in a ? lineSentences(db, solver, a.tree) : [] },
    outs: (a.outs?.outs ?? []).flatMap((out) => {
      const card = cardOf(out.print)
      return card ? [outWords(out, card)] : []
    }),
    notConsidered: (a.notConsidered ?? []).flatMap((print) => {
      const card = cardOf(print)
      return card ? [card.name] : []
    }),
    skipped: a.skipped ?? [],
    ...(a.solver && { solver: a.solver }),
  }
}

/** An out as the report names it: the card's name, an Ability in play with its Pokémon, and
 *  where it is when not in the deck ("Ultra Ball (in your hand)"). */
function outWords(out: Out, card: Card): string {
  if (out.ability) return `${out.ability} (${card.name})`
  return out.place === 'hand' ? `${card.name} (in your hand)` : card.name
}

/** The most draws, and groups a draw, a report carries: a big answer's full section runs to
 *  megabytes (thousands of groups), too much to send. `solver/tests/report.rs` prints it all. */
export const REPORT_DRAWS = 40
export const REPORT_GROUPS = 20

/** The solver section as a report carries it: the first `REPORT_DRAWS` draws in the tree's
 *  order, each with its `REPORT_GROUPS` likeliest groups (in the order built), and how many of
 *  each were left out. */
export function reportedSolver(solver: SolverReport): ReportedSolver {
  const draws = solver.draws.slice(0, REPORT_DRAWS).map((draw) => {
    if (draw.groups.length <= REPORT_GROUPS) return draw
    const kept = new Set(
      [...draw.groups].sort((a, b) => b.chance - a.chance).slice(0, REPORT_GROUPS),
    )
    const left = draw.groups.filter((g) => !kept.has(g))
    return {
      ...draw,
      groups: draw.groups.filter((g) => kept.has(g)),
      groupsLeft: {
        count: left.length,
        chance: left.reduce((sum, g) => sum + g.chance, 0),
      },
    }
  })
  const drawsLeft = solver.draws.length - draws.length
  return { ...solver, draws, ...(drawsLeft > 0 && { drawsLeft }) }
}

/** A solver section trimmed for a report (`reportedSolver`). */
export type ReportedSolver = Omit<SolverReport, 'draws'> & {
  draws: (SolverReport['draws'][number] & { groupsLeft?: { count: number; chance: number } })[]
  /** Draws past `REPORT_DRAWS`, left out. */
  drawsLeft?: number
}
