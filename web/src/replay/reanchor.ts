// Notes and goals are keyed by record node. When a finished import's answers change and the
// record is rebuilt, each one follows its action: the same turn, the same action (its
// content, and its position among that turn's actions), not the raw node number.
import { lineThrough, parentOf, tableChanges } from '../game/replay.ts'
import type { GameRecord, Solver } from '../game/solver.ts'
import type { NoteAt } from './replay.ts'

/** An action of the main line, named so it can be found in a rebuilt record. */
export interface Anchor {
  /** Global turn number the action belongs to (0: setup). */
  turn: number
  /** The action's content without its changes (what it did to the cards). */
  sig: string
  /** Its position among that turn's actions. */
  nth: number
  /** Which of that turn's identical actions it is (the first, the second...). */
  same: number
}

/** Each main-line node's anchor, by node number. */
/** The prints the record names for its card ids (drawn, taken from the deck, revealed). */
function printsOf(record: GameRecord): Map<number, string> {
  const prints = new Map<number, string>()
  for (const { action } of record.nodes)
    for (const change of action.changes) {
      if (change.type === 'draw' || change.type === 'fromDeck')
        for (const c of change.cards) if (c.card) prints.set(c.id, c.card)
      if (change.type === 'reveal')
        for (const [id, print] of Object.entries(change.cards)) prints.set(Number(id), print)
    }
  return prints
}

/** Fields of an action that name a card instance. Instance ids can be renumbered when an
 *  answer changes, so the signature names the card by its print (or by nothing). */
const ID_FIELDS = ['card', 'onto', 'pokemon', 'to', 'from']

/** Each main-line node's anchor, by node number. */
export function anchorsOf(record: GameRecord): Record<number, Anchor> {
  const anchors: Record<number, Anchor> = {}
  const prints = printsOf(record)
  let turn = 0
  let nth = 0
  let seen = new Map<string, number>()
  for (const node of lineThrough(record)) {
    const {
      changes: _changes,
      flag: _flag,
      ...content
    } = record.nodes[node].action as {
      changes: unknown
      flag?: unknown
      type: string
    } & Record<string, unknown>
    for (const field of ID_FIELDS)
      if (typeof content[field] === 'number') content[field] = prints.get(content[field]) ?? '?'
    // A turn starts with its startTurn action, which is its first.
    if (content.type === 'startTurn') {
      turn += 1
      nth = 0
      seen = new Map()
    }
    const sig = JSON.stringify(content)
    const same = seen.get(sig) ?? 0
    seen.set(sig, same + 1)
    anchors[node] = { turn, sig, nth, same }
    nth += 1
  }
  return anchors
}

/** A finished import the player added to (docs/live-import.md, Sessions): the record with their
 *  changes in it, which the import no longer makes again. */
export interface Added {
  record: GameRecord
  /** How many of its nodes the import made: the player's are those from here on. */
  imported: number
}

/** The names the player gave unknown cards, by the node they are at. */
export function namesIn(record: GameRecord): { node: number; id: number; card: string }[] {
  return record.nodes.flatMap(({ action }, node) =>
    action.changes.flatMap((c) =>
      c.type === 'nameCard' ? [{ node, id: c.id, card: c.card }] : [],
    ),
  )
}

/** An action without the prints it names (nor the names the player gave there): what an answer about a
 *  print leaves the same. */
const shapeOf = (action: GameRecord['nodes'][number]['action']) =>
  JSON.stringify({ ...action, changes: tableChanges(action.changes) }, (key, value) => {
    if (key === 'card' && typeof value === 'string') return ''
    if (key === 'contents') return undefined
    // A reveal's cards, print by id.
    if (key === 'cards' && !Array.isArray(value)) return Object.keys(value as object)
    return value as unknown
  })

/** The player's nodes put into a rebuilt record of the same import. One moves when the actions up
 *  to the node it hangs from are the same but for the prints they name, so every card id still
 *  means the same card; the rest, and what hangs from them, are left out (`lost` counts them,
 *  `lostPlays` the plays among them, each with all its actions).
 *  One the rebuilt table can't hold any more (a card moved out of the deck that an answer now puts
 *  in the prizes), as `check` says, is left out too. `nodes`: where each moved node went.
 *  A name given at one of the import's own nodes is given again when the actions up to it are the
 *  same, unless the rebuilt game refuses it (`lostNames` counts those). */
export function moveAdded(
  added: Added | undefined,
  imported: GameRecord,
  { check, nameCard }: Pick<Solver, 'check' | 'nameCard'>,
): {
  record: GameRecord
  nodes: Map<number, number>
  lost: number
  lostPlays: number
  lostNames: number
} {
  const nodes = new Map<number, number>()
  if (!added) return { record: imported, nodes, lost: 0, lostPlays: 0, lostNames: 0 }
  const old = added.record.nodes
  let same = 0
  while (
    same < Math.min(added.imported, imported.nodes.length) &&
    shapeOf(old[same].action) === shapeOf(imported.nodes[same].action)
  )
    same++
  let rebuilt = imported
  let lostNames = 0
  for (const { node, id, card } of namesIn(added.record)) {
    if (node >= added.imported) continue
    if (node < same)
      try {
        rebuilt = nameCard(rebuilt, node, [id], card)
        continue
      } catch {
        // An answer may name it now: the same card isn't lost.
        if (printsOf(imported).get(id) === card) continue
      }
    lostNames++
  }
  const refused = new Set<number>()
  let record = rebuilt
  for (;;) {
    nodes.clear()
    const out = [...rebuilt.nodes]
    for (let i = added.imported; i < old.length; i++) {
      const was = parentOf(added.record, i)
      const parent = was === null || was < same ? was : nodes.get(was)
      if (parent === undefined || refused.has(i)) continue
      nodes.set(i, out.length)
      // A board set up from a node that isn't there any more is still a board.
      const { setUpFrom: from, ...node } = old[i]
      const setUpFrom = from === undefined || from < same ? from : nodes.get(from)
      out.push({ ...node, parent, ...(setUpFrom === undefined ? {} : { setUpFrom }) })
    }
    if (nodes.size === 0) break
    record = { ...rebuilt, nodes: out }
    const wrong = new Set(check(record).map((e) => e.node))
    const bad = [...nodes].filter(([, node]) => wrong.has(node))
    if (bad.length === 0) break
    for (const [i] of bad) refused.add(i)
    record = rebuilt
  }
  let lost = 0
  let lostPlays = 0
  let inPlay = false
  for (let i = added.imported; i < old.length; i++) {
    const { action, startsPlay } = old[i]
    inPlay = startsPlay || (inPlay && action.type !== 'byHand' && action.type !== 'setUp')
    if (nodes.has(i)) continue
    if (startsPlay) lostPlays++
    else if (!inPlay) lost++
  }
  return {
    record,
    nodes,
    lost,
    lostPlays,
    lostNames,
  }
}

/** The anchors of items at nodes of `record` (null for the start, which needs none). */
export function anchorItems(items: { node: NoteAt }[], record: GameRecord): (Anchor | null)[] {
  const at = anchorsOf(record)
  return items.map((i) => (i.node === null ? null : (at[i.node] ?? null)))
}

/** The node of a rebuilt record holding the same action: at the same position of the same
 *  turn when it's the same action there, else the same one among that turn's identical
 *  actions. Null when there is none. */
function findNode(anchor: Anchor, rebuilt: Record<number, Anchor>): number | null {
  const inTurn = Object.entries(rebuilt)
    .map(([node, a]) => ({ node: Number(node), a }))
    .filter(({ a }) => a.turn === anchor.turn && a.sig === anchor.sig)
  const found =
    inTurn.find(({ a }) => a.nth === anchor.nth) ?? inTurn.find(({ a }) => a.same === anchor.same)
  return found?.node ?? null
}

/** `items` moved to the nodes of the same actions in `rebuilt`; `anchors[i]` is item i's
 *  anchor from the old record. Items at the start stay there; items whose action can't be
 *  found are in `lost`. With `added`, an item at a node of the player's goes where it went
 *  (`moveAdded`). */
export function moveToRebuilt<T extends { node: NoteAt }>(
  items: T[],
  anchors: (Anchor | null)[],
  rebuilt: GameRecord,
  added?: { imported: number; nodes: Map<number, number> },
): { moved: T[]; lost: T[] } {
  const at = anchorsOf(rebuilt)
  const moved: T[] = []
  const lost: T[] = []
  items.forEach((item, i) => {
    if (item.node === null) return void moved.push(item)
    const anchor = anchors[i]
    const node =
      added && item.node >= added.imported
        ? (added.nodes.get(item.node) ?? null)
        : anchor
          ? findNode(anchor, at)
          : null
    if (node === null) lost.push(item)
    else moved.push({ ...item, node })
  })
  return { moved, lost }
}
