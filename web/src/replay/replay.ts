// A Replay: a record, plus the goals set at its nodes and notes (GLOSSARY.md). Shared as a
// Replay file (replayFile.ts).
import type { GameRecord } from '../game/solver.ts'
import type { Thinning } from '../game/types/Thinning'

/** Where a note sits: a node of the record (its node number, branches included), or null for
 *  the start (node 0 of a new game). */
export type NoteAt = number | null

/** A player's text on the start or a node of the record; never in the record. */
export interface ReplayNote {
  node: NoteAt
  text: string
}

/** One row of a goal's builder: its part, and what the part needs. `key` is a card picker
 *  key; Pokémon are named (`pokemon`), never a card on the board. `energy: null` is any
 *  Energy. */
export type GoalPart =
  | { part: 'inHand'; key: string; atLeast: number }
  | { part: 'inPlay'; key: string; atLeast: number; where: InPlayWhere }
  | { part: 'canAttack'; pokemon: string; attack: string }
  | { part: 'energyAttached'; atLeast: number; energy: string | null; pokemon: string }

/** Where an In play row counts: in play (the Stadium too), Active, or on the Bench. */
export type InPlayWhere = 'inPlay' | 'active' | 'bench'
const WHERE: readonly string[] = ['inPlay', 'active', 'bench']

/** A custom group made in the goal builder, saved with its goal: card ids, as picker keys
 *  name them (`card:<id>`). */
export interface ReplayGroup {
  key: string
  name: string
  cards: string[]
}

/** The goal builder's horizon: This turn or Next turn in a turn; By your turn 1 or 2 in the
 *  setup (node 0 of a new game, an import's setup nodes). */
export type GoalHorizon = 'thisTurn' | 'nextTurn' | 'yourTurn1' | 'yourTurn2'

const HORIZONS: readonly GoalHorizon[] = ['thisTurn', 'nextTurn', 'yourTurn1', 'yourTurn2']

/** Whether this version runs a goal: this turn, any of the builder's parts (M6b 12). Any
 *  other goal (Next turn, or from the setup by your turn 1 or 2, owner 2026-12-04) opens and
 *  shows, marked "Not available yet", with no run; a goal of this turn the line rules don't
 *  answer yet says so after its run. */
export function isAvailable(goal: Pick<ReplayGoal, 'horizon'>): boolean {
  return goal.horizon === 'thisTurn'
}

/** Going first or second, for a setup goal on a record that doesn't say (node 0). */
export type GoalGoing = 'first' | 'second'

/** A goal set at a node, kept as the builder's rows so Edit reopens it exactly. Never its
 *  results. */
export interface ReplayGoal {
  /** Names the goal while the page is open; not saved in a Replay file (numbered on reading). */
  id: number
  node: NoteAt
  /** The builder's rows: every group must hold; within a group, any one part. */
  rows: GoalPart[][]
  horizon: GoalHorizon
  /** A setup goal's going first or second, when the record doesn't say. */
  going?: GoalGoing
  /** The custom groups its rows can name; none when it has none. */
  groups?: ReplayGroup[]
  /** How much thinning the analysis tries (docs/solver.md, "The thinning option"); none:
   *  `DEFAULT_THINNING`. */
  thinning?: Thinning
  note?: string
}

const THINNINGS: readonly Thinning[] = ['all', 'noSearches', 'none']

/** The thinning option's default while the owner explores (docs/solver.md). */
export const DEFAULT_THINNING: Thinning = 'noSearches'

/** The level the goal builder starts at (owner, 2026-12-10): a goal is stored with the level
 *  picked, so this never changes what a stored goal runs at. */
export const BUILDER_THINNING: Thinning = 'none'

/** A goal's thinning level. */
export function thinningOf(goal: Pick<ReplayGoal, 'thinning'>): Thinning {
  return goal.thinning ?? DEFAULT_THINNING
}

export interface Replay {
  record: GameRecord
  notes: ReplayNote[]
  goals: ReplayGoal[]
}

/** A note's limit, a node's or a goal's (docs/replay-viewer.md, Goals and notes). */
export const MAX_NOTE = 2000

function readPart(value: unknown): GoalPart | null {
  const p = value as Record<string, unknown> | null
  const text = (v: unknown): v is string => typeof v === 'string'
  const count = (v: unknown): v is number => Number.isInteger(v) && (v as number) >= 1
  switch (p?.part) {
    case 'inHand':
      return text(p.key) && count(p.atLeast)
        ? { part: 'inHand', key: p.key, atLeast: p.atLeast }
        : null
    case 'inPlay':
      return text(p.key) && count(p.atLeast) && text(p.where) && WHERE.includes(p.where)
        ? { part: 'inPlay', key: p.key, atLeast: p.atLeast, where: p.where as InPlayWhere }
        : null
    case 'canAttack':
      return text(p.pokemon) && text(p.attack)
        ? { part: 'canAttack', pokemon: p.pokemon, attack: p.attack }
        : null
    case 'energyAttached':
      return count(p.atLeast) && (p.energy === null || text(p.energy)) && text(p.pokemon)
        ? { part: 'energyAttached', atLeast: p.atLeast, energy: p.energy, pokemon: p.pokemon }
        : null
    default:
      return null
  }
}

/** Stored goals (a Replay file's), numbered in order; none stored is none. A goal that isn't
 *  understood whole (a part or horizon from a newer version) makes them all unreadable: null,
 *  never a goal read in part. */
export function readGoals(value: unknown): ReplayGoal[] | null {
  if (value === undefined) return []
  if (!Array.isArray(value)) return null
  const goals: ReplayGoal[] = []
  for (const g of value as Partial<ReplayGoal>[]) {
    const at = g?.node
    const horizon = g.horizon
    if (!(typeof at === 'number' || at === null)) return null
    if (horizon === undefined || !HORIZONS.includes(horizon)) return null
    const going = g.going
    if (going !== undefined && going !== 'first' && going !== 'second') return null
    if (!Array.isArray(g.rows) || g.rows.length === 0) return null
    const rows: GoalPart[][] = []
    for (const row of g.rows as unknown[]) {
      if (!Array.isArray(row) || row.length === 0) return null
      const parts = row.map(readPart)
      if (parts.some((p) => p === null)) return null
      rows.push(parts as GoalPart[])
    }
    const goal: ReplayGoal = { id: goals.length, node: at, rows, horizon }
    if (going !== undefined) goal.going = going
    if (g.thinning !== undefined) {
      if (!THINNINGS.includes(g.thinning)) return null
      goal.thinning = g.thinning
    }
    if (g.groups !== undefined) {
      const groups = readGroups(g.groups)
      if (groups === null) return null
      goal.groups = groups
    }
    if (typeof g.note === 'string' && g.note !== '') goal.note = g.note.slice(0, MAX_NOTE)
    goals.push(goal)
  }
  return goals
}

function readGroups(value: unknown): ReplayGroup[] | null {
  if (!Array.isArray(value)) return null
  const groups: ReplayGroup[] = []
  for (const g of value as Partial<ReplayGroup>[]) {
    if (typeof g?.key !== 'string' || typeof g.name !== 'string' || !Array.isArray(g.cards))
      return null
    if (!g.cards.every((c) => typeof c === 'string')) return null
    groups.push({ key: g.key, name: g.name, cards: [...g.cards] })
  }
  return groups
}

/** The well-formed notes of those stored (a Replay file's). */
export function readNotes(value: unknown): ReplayNote[] {
  if (!Array.isArray(value)) return []
  const notes: ReplayNote[] = []
  for (const n of value as Partial<ReplayNote>[]) {
    const at = n?.node
    if ((typeof at === 'number' || at === null) && typeof n.text === 'string' && n.text !== '')
      notes.push({ node: at, text: n.text.slice(0, MAX_NOTE) })
  }
  return notes
}

/** The most of a note a glimpse shows (the timeline's tip). */
const GLIMPSE = 20

/** A note on one line, capped at a word near `GLIMPSE` characters with "…" when longer. */
export function noteGlimpse(text: string): string {
  const one = text.trim().split(/\s+/).join(' ')
  if (one.length <= GLIMPSE) return one
  const space = one.slice(0, GLIMPSE + 1).lastIndexOf(' ')
  return `${one.slice(0, space > 0 ? space : GLIMPSE)}…`
}
