// A card whose print an import question asks about, as the board shows it at the question:
// a question mark with the card's name (every option has it), never the print the record
// uses for now (docs/live-import.md, Question screen).
import type { Action } from '../game/types/Action'
import type { Record as GameRecord } from '../game/types/Record'
import type { State } from '../game/solver.ts'

const PREFIX = '?:'

/** The print the board shows for a card named `name` whose print is in question. */
export function questionPrint(name: string): string {
  return PREFIX + name
}

/** The card's name, for a print in question; null for a real print. */
export function questionName(print: string | null | undefined): string | null {
  return print?.startsWith(PREFIX) ? print.slice(PREFIX.length) : null
}

/** `state` with the cards `ids` shown as `print`. */
export function maskState(state: State, ids: number[], print: string): State {
  const cards = { ...state.cards }
  for (const id of ids) if (cards[id]) cards[id] = { ...cards[id], card: print }
  return { ...state, cards }
}

/** `record` with node `node`'s action naming the cards `ids` as `print` wherever it names a
 *  print (cards drawn or searched, cards revealed). */
export function maskNode(record: GameRecord, node: number, ids: number[], print: string) {
  const masked = new Set(ids)
  const action = record.nodes[node].action
  const changes = action.changes.map((c) => {
    if (c.type === 'draw' || c.type === 'fromDeck')
      return {
        ...c,
        cards: c.cards.map((n) => (masked.has(n.id) && n.card ? { ...n, card: print } : n)),
      }
    if (c.type === 'reveal')
      return {
        ...c,
        cards: Object.fromEntries(
          Object.entries(c.cards).map(([id, p]) => [id, masked.has(Number(id)) ? print : p]),
        ),
      }
    return c
  })
  const nodes = [...record.nodes]
  nodes[node] = { ...nodes[node], action: { ...action, changes } as Action }
  return { ...record, nodes }
}
