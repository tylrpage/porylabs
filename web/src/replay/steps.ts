// What the viewer shows for each action of the line: the log entry, its timeline markers,
// and what it did to the board.
import type { CardDb } from '../cards/db.ts'
import { questionName } from './questionPrint.ts'
import {
  childrenOf,
  Describer,
  focusOf,
  playStart,
  turnLabel,
  turnPlayer,
  type CardLookup,
  type CardRef,
  type Focus,
  type Part,
} from '../game/replay.ts'
import type { GameRecord, State } from '../game/solver.ts'

export interface Described {
  text: Part[]
}

export interface LogStep extends Described {
  node: number
  /** The player who acted, if the action has one. */
  actor: number | null
  changes: Described[]
  /** A change by hand (docs/adding-plays.md): its text is what it changed, tagged "By hand". */
  byHand: boolean
  /** Part of a play made here with the engine, tagged "Play". */
  play: boolean
  /** The card for the thumbnail. */
  main: CardRef | null
  /** Global turn number after the action (0: setup). */
  turn: number
  /** "Your turn 2". */
  turnText: string
  /** Whose turn it is (null during setup). */
  turnOwner: number | null
  focus: Focus
  /** For a Knock Out: whose Pokémon it was, and "Psyduck Knocked Out". */
  ko?: { owner: number; text: string }
  /** Other children of this node's parent: branches off the line shown, or back to it. And the boards
   *  set up from this node; on such a board, the node it was set up from. */
  branches: { node: number; label: string }[]
}

export function cardLookup(db: CardDb): CardLookup {
  return {
    attackName: (print, position) => {
      const card = db.cardOfPrint(print)
      return card?.kind === 'pokemon' ? card.attacks[position]?.name : undefined
    },
    abilityName: (print) => {
      const card = db.cardOfPrint(print)
      return card?.kind === 'pokemon' ? card.abilities[0]?.name : undefined
    },
  }
}

/** `states[k]` is the state after the first k nodes of `line` (`states[0]`: the start). */
export function buildSteps(
  db: CardDb,
  record: GameRecord,
  line: number[],
  states: State[],
): LogStep[] {
  const lookup = cardLookup(db)
  const steps: LogStep[] = []
  for (let k = 1; k < states.length; k++) {
    const node = line[k - 1]
    const action = record.nodes[node].action
    const before = states[k - 1]
    const after = states[k]
    const d = new Describer(record.viewpoint, before, after, lookup)
    const parent = k === 1 ? null : line[k - 2]
    const { setUpFrom } = record.nodes[node]
    // A board set up from a position is a line of its own from the start: it is listed at that position.
    const siblings = childrenOf(record, parent).filter(
      (n) => record.nodes[n].setUpFrom === undefined,
    )
    const boards = record.nodes.flatMap((n, i) => (n.setUpFrom === node ? [i] : []))
    const turnOwner =
      after.turn === 0 || after.firstPlayer === null
        ? null
        : turnPlayer(after.turn, after.firstPlayer)
    let ko: LogStep['ko']
    if (action.type === 'knockOut') {
      const mon = d.pokemon(action.pokemon)
      const name = mon.print ? (db.cardOfPrint(mon.print)?.name ?? 'Pokémon') : 'Pokémon'
      ko = { owner: mon.owner ?? 0, text: `${name} Knocked Out` }
    }
    const focus = focusOf(action, before, after)
    // The starters are turned face up on the board; a strip of them in the caption would only
    // repeat them (and covered the Active Spots at every game start). They stay highlighted.
    if (action.type === 'revealStart') focus.seen = []
    // The placing put every card there: highlighting them all would point at nothing.
    if (action.type === 'setUp')
      Object.assign(focus, { touched: new Set(), decks: new Set(), seen: [] })
    steps.push({
      node,
      // These sentences name the player themselves.
      actor:
        'player' in action && action.type !== 'chooseFirst' && action.type !== 'setUp'
          ? action.player
          : null,
      text: d.action(action),
      byHand: action.type === 'byHand',
      play: playStart(record, node) !== null,
      changes: [
        // A change by hand's text already says them, but not a name given there.
        ...(action.type === 'byHand'
          ? action.changes.filter((c) => c.type === 'nameCard')
          : action.changes
        ).map((c) => ({
          text: action.type === 'setUp' ? d.placing(c) : d.change(c),
        })),
        ...(action.type === 'setUp' ? d.facts(action.facts ?? {}).map((text) => ({ text })) : []),
        // A run of one card's triggers that changed nothing, as one entry (a Live import).
        ...(action.type === 'trigger' && action.affected?.length
          ? [{ text: [`Affected: ${action.affected.join(', ')}`] }]
          : []),
      ],
      main: d.mainCard(action),
      turn: after.turn,
      turnText: turnLabel(after.turn, after.firstPlayer, record.viewpoint),
      turnOwner,
      focus,
      ko,
      branches: [
        ...(setUpFrom === undefined
          ? siblings
              .filter((n) => n !== node)
              .map((n) => ({
                node: n,
                label:
                  n === siblings[0] ? 'Back to the main line' : (record.nodes[n].label ?? 'Branch'),
              }))
          : [{ node: setUpFrom, label: 'Back to where it was set up from' }]),
        ...boards.map((n) => ({ node: n, label: 'Board set up from here' })),
      ],
    })
  }
  return steps
}

/** A run of positions in the same turn, for the timeline. Positions are 0..steps.length. */
export interface TurnSpan {
  from: number
  to: number
  turn: number
  owner: number | null
  text: string
}

export function turnSpans(steps: LogStep[]): TurnSpan[] {
  const spans: TurnSpan[] = [{ from: 0, to: 0, turn: 0, owner: null, text: 'Setup' }]
  steps.forEach((s, i) => {
    const last = spans[spans.length - 1]
    if (s.turn === last.turn) last.to = i + 1
    else spans.push({ from: i + 1, to: i + 1, turn: s.turn, owner: s.turnOwner, text: s.turnText })
  })
  return spans
}

/** A description as plain text, for aria labels. */
export function partsText(db: CardDb, parts: Part[]): string {
  return parts.map((p) => (typeof p === 'string' ? p : cardName(db, p.print))).join('')
}

export function cardName(db: CardDb, print: string | null): string {
  if (print === null) return 'unknown card'
  const inQuestion = questionName(print)
  if (inQuestion !== null) return inQuestion
  return db.cardOfPrint(print)?.name ?? db.printLabel(print)
}
