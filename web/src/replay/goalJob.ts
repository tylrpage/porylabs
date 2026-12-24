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
  /** The record the run is asked of: the Replay's, but for changes by hand made and names given
   *  after the turn ended, which it has just before the end. */
  record: GameRecord
  /** The node the run starts from (undefined: the start). Once the turn has ended, the position
   *  just before it did. */
  node: number | undefined
  /** The state there. */
  state: State | undefined
  /** The player whose goals run there (null: none do). */
  analyst: number | null
  /** At node 0 or an import's setup nodes: going first or second as the record says (null:
   *  it doesn't); null in a turn. */
  setup: { going: GoalGoing | null } | null
  /** The turn has ended, and a change by hand made since can't be made before its end: no goal
   *  runs there. */
  unfit?: boolean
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

/** The position a goal at `nodeShown` is asked at: that node's, or once its turn has ended, the one
 *  just before it did, with the changes by hand made and the names given since. */
function positionAsked(
  solver: Pick<Solver, 'fold'>,
  record: GameRecord,
  line: number[],
  states: readonly State[],
  nodeShown: NoteAt,
): Pick<AnalysisFrom, 'record' | 'node' | 'state' | 'unfit'> {
  const at = nodeShown === null ? 0 : line.indexOf(nodeShown) + 1
  const shown = line.slice(0, at)
  const type = (node: number) => record.nodes[node].action.type
  // The turn's end, if it comes after the turn's start on the way here.
  const end = shown.findLastIndex((n) => type(n) === 'endTurn')
  if (end < 1 || shown.slice(end).some((n) => type(n) === 'startTurn'))
    return { record, node: shown.at(-1), state: states[at] }
  const before = shown[end - 1]
  const since = shown.slice(end)
  const byHand = since.filter((n) => type(n) === 'byHand')
  const names = since
    .filter((n) => type(n) !== 'byHand')
    .flatMap((n) => record.nodes[n].action.changes.filter((c) => c.type === 'nameCard'))
  if (byHand.length === 0 && names.length === 0) return { record, node: before, state: states[end] }
  const nodes = [...record.nodes]
  const { action } = nodes[before]
  if (names.length > 0)
    nodes[before] = {
      ...nodes[before],
      action: { ...action, changes: [...action.changes, ...names] },
    }
  let node = before
  for (const n of byHand) {
    nodes.push({ ...record.nodes[n], parent: node })
    node = nodes.length - 1
  }
  const asked = { ...record, nodes }
  try {
    return { record: asked, node, state: solver.fold(asked, node) }
  } catch {
    // One of them needs what the end of the turn did (a card it drew).
    return { record, node: undefined, state: undefined, unfit: true }
  }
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
