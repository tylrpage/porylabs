// Taking a branch or a set-up board out of a Replay (docs/adding-plays.md, "Removing a branch or a board").
import { parentOf, playStart } from '../game/replay.ts'
import type { GameRecord } from '../game/solver.ts'
import { namesIn } from './reanchor.ts'
import type { NoteAt, Replay } from './replay.ts'

/** The first node of the branch `node` is on: the nearest one on the way to it that isn't the first child
 *  of the node before it. A set-up board beside a game is one. Null on the record's main line. */
export function branchOf(record: GameRecord, node: NoteAt): number | null {
  const first = new Map<NoteAt, number>()
  for (let i = 0; i < record.nodes.length; i++) {
    const parent = parentOf(record, i)
    if (!first.has(parent)) first.set(parent, i)
  }
  for (let at = node; at !== null;) {
    const parent = parentOf(record, at)
    if (first.get(parent) !== at) return at
    at = parent
  }
  return null
}

/** `root` and every node after it, on branches of its own too. */
function nodesFrom(record: GameRecord, root: number): Set<number> {
  const gone = new Set([root])
  // A node comes after its parent in the record.
  for (let i = root + 1; i < record.nodes.length; i++) {
    const parent = parentOf(record, i)
    if (parent !== null && gone.has(parent)) gone.add(i)
  }
  return gone
}

/** `replay` without the branch that starts at `root`: its nodes, their goals and their notes. */
export const withoutBranch = (replay: Replay, root: number): Replay =>
  without(replay, nodesFrom(replay.record, root))

/** The nodes after `node`, on every branch from it. */
function nodesAfter(record: GameRecord, node: number): Set<number> {
  const after = nodesFrom(record, node)
  after.delete(node)
  return after
}

/** `replay` without all that comes after `node`: the same one when nothing does. */
export function withoutAfter(replay: Replay, node: number): Replay {
  const gone = nodesAfter(replay.record, node)
  return gone.size === 0 ? replay : without(replay, gone)
}

/** `replay` without these nodes, and without their goals and notes. Whatever hangs from one is one of them. The
 *  other nodes keep their order, so each goes on being the main line or the branch it was; a board set up from
 *  a node that went stays, and doesn't say from where any more. */
function without({ record, notes, goals }: Replay, gone: ReadonlySet<number>): Replay {
  const first = Math.min(...gone)
  const now = new Map<number, number>()
  const nodes: GameRecord['nodes'] = []
  record.nodes.forEach((node, i) => {
    if (gone.has(i)) return
    now.set(i, nodes.length)
    // Nothing before the first of them changes. After it, one that hangs from the node before it still does:
    // both stay.
    if (i < first) return void nodes.push(node)
    const { parent, setUpFrom, ...rest } = node
    const from = setUpFrom === undefined ? undefined : now.get(setUpFrom)
    nodes.push({
      ...(parent === undefined ? {} : { parent: parent === null ? null : now.get(parent)! }),
      ...(from === undefined ? {} : { setUpFrom: from }),
      ...rest,
    })
  })
  const kept = <T extends { node: NoteAt }>(items: T[]) =>
    items
      .filter((i) => i.node === null || !gone.has(i.node))
      .map((i) => (i.node === null ? i : { ...i, node: now.get(i.node) ?? i.node }))
  return { record: { ...record, nodes }, notes: kept(notes), goals: kept(goals) }
}

export interface GoesWith {
  plays: number
  /** Changes by hand. */
  byHand: number
  /** Actions that are neither, of a branch a file came with. */
  actions: number
  /** Names given to unknown cards. */
  names: number
  goals: number
  notes: number
  /** The boards set up from it, which stay. */
  boards: number
}

/** What goes with the branch that starts at `root`, besides the placing of a set-up board. */
export const goesWith = (replay: Replay, root: number): GoesWith =>
  counted(replay, nodesFrom(replay.record, root))

/** What comes after `node`, on every branch from it. */
export const goesAfter = (replay: Replay, node: number): GoesWith =>
  counted(replay, nodesAfter(replay.record, node))

function counted({ record, notes, goals }: Replay, gone: ReadonlySet<number>): GoesWith {
  const at = [...gone].map((i) => ({ ...record.nodes[i], inPlay: playStart(record, i) !== null }))
  const there = (items: { node: NoteAt }[]) =>
    items.filter((i) => i.node !== null && gone.has(i.node)).length
  return {
    plays: at.filter((n) => n.startsPlay).length,
    byHand: at.filter((n) => n.action.type === 'byHand').length,
    actions: at.filter((n) => !n.inPlay && n.action.type !== 'byHand' && n.action.type !== 'setUp')
      .length,
    names: there(namesIn(record)),
    goals: there(goals),
    notes: there(notes),
    boards: record.nodes.filter((n) => n.setUpFrom !== undefined && gone.has(n.setUpFrom)).length,
  }
}
