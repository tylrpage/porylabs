// Naming an unknown card (docs/adding-plays.md, "Built: naming a card"): which cards nobody can tell apart, and
// what one is picked from. Whether it can be that card is Rust's to say (game::name_card).
import type { GameRecord, State } from '../game/solver.ts'
import type { Shown } from './context.ts'

/** When each card came off its deck: the node and the change. */
function cameOff(record: GameRecord): Map<number, string> {
  const came = new Map<number, string>()
  record.nodes.forEach(({ action }, node) =>
    action.changes.forEach((c, i) => {
      if (c.type !== 'draw' && c.type !== 'fromDeck') return
      for (const { id } of c.cards) if (!came.has(id)) came.set(id, `${node}.${i}`)
    }),
  )
  return came
}

/** Unknown cards of one pile in groups nobody can tell apart: one is named as any of its group. Their own
 *  player can tell theirs apart by when they came off the deck. */
export function alikeGroups(record: GameRecord, state: State, ids: number[]): number[][] {
  if (ids.length === 0) return []
  const { owner } = state.cards[ids[0]]
  const came =
    record.viewpoint === 'all' || record.viewpoint === owner ? cameOff(record) : undefined
  const groups = new Map<string | undefined, number[]>()
  for (const id of ids) groups.set(came?.get(id), [...(groups.get(came?.get(id)) ?? []), id])
  return [...groups.values()]
}

/** What an unknown card is picked from: its owner's decklist when the record has one, else every
 *  Standard card, the ones of theirs known at this position first. */
export function nameChoices(
  record: GameRecord,
  state: State,
  owner: number,
  pick: (print: string) => void,
): Shown {
  const decklist = record.start.players[owner].deck.contents ?? record.players[owner].decklist
  const item = (print: string, count: number) => ({ print, count, pick: () => pick(print) })
  if (decklist)
    return {
      kind: 'list',
      title: 'Which card of the decklist is it?',
      sections: [{ items: decklist.map(([print, count]) => item(print, count)) }],
    }
  const theirs = Object.entries(state.cards)
    .filter(([, c]) => c.owner === owner && c.card !== null)
    .sort(([a], [b]) => Number(b) - Number(a))
    .map(([, c]) => c.card!)
  return {
    kind: 'anyCard',
    title: 'Which card is it?',
    first: {
      label: 'Already known in this game',
      items: [...new Set(theirs)].map((print) => item(print, 1)),
    },
    pick,
  }
}
