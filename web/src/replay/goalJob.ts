// Where a goal of the Analysis tab runs from, and the run's job (docs/replay-viewer.md, The
// Analysis tab). Shared by the Replay page and the report repro script
// (`web/scripts/repro/repro.ts`), so a report reruns exactly the job the page sent.
import type { CardDb } from '../cards/db.ts'
import type { DeckEntry } from '../deck/parse.ts'
import { lineThrough, turnPlayer } from '../game/replay.ts'
import type { GameRecord, Solver, State } from '../game/solver.ts'
import { goalOf, playerEntries, resolveStored } from './goals.ts'
import { isAvailable, thinningOf, type GoalGoing, type NoteAt, type ReplayGoal } from './replay.ts'
import type { RunSpec } from './useGoalRuns.ts'

/** Where analysis runs from at the node shown. */
export interface AnalysisFrom {
  /** The record the run is asked of: the Replay's, but for changes by hand made after your turn
   *  ended (`beforeTheEnd`). */
  record: GameRecord
  /** The node the run starts from (undefined: the start). At "Ended your turn", the node
   *  just before the turn ended. */
  node: number | undefined
  /** The state there. */
  state: State | undefined
  /** The player whose goals run there (null: none do). */
  analyst: number | null
  /** At node 0 or an import's setup nodes: going first or second as the record says (null:
   *  it doesn't); null in a turn. */
  setup: { going: GoalGoing | null } | null
}

/** Where analysis runs from with `nodeShown` shown, on any line of the record: `line` is a line
 *  through it and `states` the state before any of its nodes, then after each. Always the turn
 *  player's knowledge; at node 0 or an import's setup nodes, the record's player (Player 1 on an
 *  all-seeing record), going first or second as the line on from `nodeShown` says. */
export function analysisFrom(
  solver: Pick<Solver, 'fold'>,
  record: GameRecord,
  line: number[],
  states: readonly State[],
  nodeShown: NoteAt,
): AnalysisFrom {
  const { state, ...at } = positionAsked(solver, record, line, states, nodeShown)
  const mover =
    state?.phase === 'play' && state.firstPlayer !== null
      ? turnPlayer(state.turn, state.firstPlayer)
      : null
  const yourTurn = mover !== null && (record.viewpoint === 'all' || record.viewpoint === mover)
  const inSetup = state?.phase === 'setup'
  const you = record.viewpoint === 'all' ? 0 : record.viewpoint
  const first = inSetup ? firstPlayer(solver, record, nodeShown) : null
  return {
    ...at,
    state,
    analyst: yourTurn ? mover : inSetup ? you : null,
    setup: inSetup ? { going: first === null ? null : first === you ? 'first' : 'second' } : null,
  }
}

/** The position a goal at `nodeShown` is asked at: that node's, or at "Ended your turn" the one just
 *  before, with the changes by hand made since. */
function positionAsked(
  solver: Pick<Solver, 'fold'>,
  record: GameRecord,
  line: number[],
  states: readonly State[],
  nodeShown: NoteAt,
): Pick<AnalysisFrom, 'record' | 'node' | 'state'> {
  const at = nodeShown === null ? 0 : line.indexOf(nodeShown) + 1
  const kind = (k: number) => (k > 0 ? record.nodes[line[k - 1]].action.type : null)
  let ended = at
  while (kind(ended) === 'byHand') ended--
  const from = kind(ended) === 'endTurn' ? ended - 1 : at
  const node = from > 0 ? line[from - 1] : undefined
  if (from < at && ended < at) {
    const moved = beforeTheEnd(record, node ?? null, line.slice(ended, at))
    try {
      const last = moved.nodes.length - 1
      return { record: moved, node: last, state: solver.fold(moved, last) }
    } catch {
      // They need something the end of the turn did: the position as it is, the turn over.
      return { record, node: line[at - 1], state: states[at] }
    }
  }
  return { record, node, state: states[from] }
}

/** `record` with these changes by hand, made after a turn ended, made again just before it did. */
function beforeTheEnd(record: GameRecord, before: number | null, byHand: number[]): GameRecord {
  const n = record.nodes.length
  const again = byHand.map((node, i) => ({
    ...record.nodes[node],
    parent: i === 0 ? before : n + i - 1,
  }))
  return { ...record, nodes: [...record.nodes, ...again] }
}

/** Who goes first on the line on from `node`, when it says. */
function firstPlayer(
  solver: Pick<Solver, 'fold'>,
  record: GameRecord,
  node: NoteAt,
): number | null {
  const line = lineThrough(record, node ?? undefined)
  try {
    return solver.fold(record, line.at(-1)).firstPlayer
  } catch {
    // The line can't be folded to its end: what it says is not known.
    return null
  }
}

/** The cards the analyst's goals can name there (`AnalysisFrom`'s state and analyst). */
export function analysisEntries(
  db: CardDb,
  record: GameRecord,
  state: State | undefined,
  analyst: number | null,
): DeckEntry[] {
  return state && analyst !== null ? playerEntries(db, record, state, analyst) : []
}

/** A goal's run from there: its job and what its result shows; null when it can't run.
 *  `cards` is the record's `analysisCards`. */
export function goalRunSpec(
  db: CardDb,
  solver: Solver,
  from: AnalysisFrom,
  entries: DeckEntry[],
  goal: ReplayGoal,
  cards: string,
): RunSpec | null {
  const { record, analyst, node } = from
  if (analyst === null || !isAvailable(goal)) return null
  let unnamedPrizes = 0
  try {
    const known = solver.knowledge(record, node, analyst as 0 | 1)
    unnamedPrizes = known.players[analyst].ownDeck?.unnamedPrizes ?? 0
  } catch {
    // No line about unnamed prizes.
  }
  const parts = resolveStored(entries, goal.rows, goal.groups)
  return {
    job: {
      record: JSON.stringify(record),
      node,
      goal: JSON.stringify(goalOf(db, parts)),
      horizon: goal.horizon,
      cards,
      ...(goal.going ? { going: goal.going } : {}),
      thinning: thinningOf(goal),
    },
    cards: entries.map((e) => e.card),
    unnamedPrizes,
    parts,
  }
}
