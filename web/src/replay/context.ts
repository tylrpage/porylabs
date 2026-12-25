// What every part of the viewer needs: the card data, the state shown, the current action's
// focus, player names and colours, and a way to open a close-up or a card list.
import { createContext, useContext } from 'react'
import type { CardDb } from '../cards/db.ts'
import { BLANK } from '../cards/ids.ts'
import { unsupportedLabel } from '../cards/support.ts'
import type { EnergyType } from '../cards/types.ts'
import { CONDITIONS, type Focus } from '../game/replay.ts'
import type { Knowledge, State } from '../game/solver.ts'
import type { Pokemon } from '../game/types/Pokemon'
import type { Place } from './moving.ts'
import { cardName } from './steps.ts'

/** Same cards counted together; `print` null for cards the viewer doesn't know. */
export interface ListItem {
  print: string | null
  count: number
  /** Set when the list is there to pick from: what picking this one does. */
  pick?: () => void
}
export interface ListSection {
  label?: string
  /** Lines under the heading, e.g. "Order not known". */
  lines?: string[]
  items: ListItem[]
  /** Shown instead of (or after) the items, e.g. "Empty". */
  note?: string
}

/** A close-up of an option in a question: Confirm picks it. */
export interface Confirm {
  confirmed: boolean
  onConfirm(): void
  /** The button's text (default "Confirm"). */
  label?: string
}

export type Shown =
  | {
      kind: 'closeUp'
      print: string | null
      sections?: ListSection[]
      confirm?: Confirm
      /** A line under the card. */
      note?: string
    }
  /** `problem`: why the last pick wasn't taken. */
  | { kind: 'list'; title: string; sections: ListSection[]; problem?: string }
  /** Every Standard card, to pick one by its name: `first` until something is typed. */
  | {
      kind: 'anyCard'
      title: string
      first: ListSection
      pick(print: string): void
      problem?: string
    }

/** Naming the unknown cards of the position shown (docs/adding-plays.md, "Built: naming a card"). */
export interface Naming {
  /** These unknown cards of one pile, in groups nobody can tell apart. */
  groups(ids: number[]): number[][]
  /** The close-up's button that asks which card one of `ids` is. */
  button(ids: number[]): Confirm
}

/** "a": the bottom player's colour, "b": the top player's. */
export type Side = 'a' | 'b'

/** A question whose options are cards on the board (docs/live-import.md). */
export interface BoardPick {
  options: Set<number>
  picked: number | null
  confirm(id: number): void
}

/** What a by-hand tool, or a play being made, does with taps on the board. */
export interface BoardTap {
  /** A play's marks are solid, a change by hand's dashed. */
  look: 'play' | 'byHand'
  /** Whether the tool takes a tap there; elsewhere it opens a close-up or a list as usual. */
  takes(place: Place): boolean
  /** What a tap there does, in words; null when it can only say why not. */
  text(place: Place): string | null
  /** Whether the place is marked as one the tool works on. */
  marks(place: Place): boolean
  use(place: Place): void
  /** The cards picked up. */
  held: Set<number>
}

export interface Viewer {
  db: CardDb
  state: State
  /** What the viewpoint's player or players knew at this node (docs/replay-viewer.md,
   *  Knowledge); null shows the state as it is (no state to know about yet). */
  knowledge: Knowledge | null
  /** Pokémon in play (by bottom card) that used their Ability this turn. */
  abilityUsed: Set<number>
  focus: Focus | null
  /** What the focus outline means, for screen readers ("changed by this action"). */
  hitText: string
  /** Set while a by-hand tool is picked, or Play is open (docs/adding-plays.md). */
  tap: BoardTap | null
  /** Set while an unknown card can be named here. */
  naming: Naming | null
  /** Set while the board shows a question's options. */
  pick: BoardPick | null
  side(player: number): Side
  name(player: number): string
  show(shown: Shown): void
  /** Closes every close-up and list opened with `show`. */
  closeShown(): void
}

export const ViewerContext = createContext<Viewer | null>(null)

export function useViewer(): Viewer {
  const v = useContext(ViewerContext)
  if (!v) throw new Error('useViewer outside the replay viewer')
  return v
}

/** What the close-up of a card that may be unknown offers: to say which it is. */
export const nameIt = (v: Viewer, id: number, print: string | null): Confirm | undefined =>
  print === null ? v.naming?.button([id]) : undefined

/** A pile's cards as listed: by print, and the unknown ones last, each opening its close-up where it can be
 *  named. `printOf`: what the viewer knows of a card. */
export function listed(
  v: Viewer,
  ids: number[],
  printOf: (id: number) => string | null = (id) => v.state.cards[id]?.card ?? null,
): ListItem[] {
  const { naming } = v
  // A blank card is one the record knows to be nothing in particular: there is no name to give it.
  const unknown = ids.filter((id) => printOf(id) === null && v.state.cards[id]?.card !== BLANK)
  if (!naming || unknown.length === 0) return groupPrints(ids.map(printOf))
  return [
    ...groupPrints(ids.filter((id) => !unknown.includes(id)).map(printOf)),
    ...naming.groups(unknown).map((alike) => ({
      print: null,
      count: alike.length,
      pick: () => v.show({ kind: 'closeUp', print: null, confirm: naming.button(alike) }),
    })),
  ]
}

/** Groups cards by print, in order of first appearance, unknown cards last. */
export function group(state: State, ids: number[]): ListItem[] {
  return groupPrints(ids.map((id) => state.cards[id]?.card ?? null))
}

/** The same, for prints (null: an unknown card). */
export function groupPrints(prints: (string | null)[]): ListItem[] {
  const counts = new Map<string, number>()
  let unknown = 0
  for (const print of prints) {
    if (print) counts.set(print, (counts.get(print) ?? 0) + 1)
    else unknown++
  }
  const items: ListItem[] = [...counts].map(([print, count]) => ({ print, count }))
  if (unknown) items.push({ print: null, count: unknown })
  return items
}

export const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`

/** "2 Grass Energy, Ultra Ball, 1 unknown card". */
export function itemsText(db: CardDb, items: ListItem[]): string {
  return items
    .map(({ print, count }) =>
      print === null
        ? plural(count, 'unknown card')
        : `${count > 1 ? `${count} ` : ''}${cardName(db, print).replace(/^Basic /, '')}`,
    )
    .join(', ')
}

export function isTool(db: CardDb, print: string | null | undefined): boolean {
  const card = print ? db.cardOfPrint(print) : undefined
  return card?.kind === 'trainer' && card.trainer === 'Pokémon Tool'
}

/** The type a basic Energy provides; "special" for other Energy; "unknown" when not known. */
export function energyKind(
  db: CardDb,
  print: string | null | undefined,
): EnergyType | 'special' | 'unknown' {
  const card = print ? db.cardOfPrint(print) : undefined
  if (!card) return 'unknown'
  if (card.kind === 'energy' && card.basic && card.provides) return card.provides
  return 'special'
}

export function conditionLabels(mon: Pokemon): string[] {
  const c = mon.conditions
  const labels: string[] = []
  if (c.rotation) labels.push(CONDITIONS[c.rotation])
  if (c.poisoned) labels.push(CONDITIONS.poisoned)
  if (c.burned) labels.push(CONDITIONS.burned)
  return labels
}

/** "Active: Dartrix, 20 damage, 1 Grass Energy, Asleep". */
export function pokemonLabel(v: Viewer, mon: Pokemon, where: string): string {
  const { db, state } = v
  const top = mon.stack[mon.stack.length - 1]
  const print = state.cards[top]?.card ?? null
  const facts: string[] = []
  facts.push(
    mon.faceDown
      ? `face down${print ? ` (${cardName(db, print)})` : ''}`
      : `${cardName(db, print)}${unsupportedLabel(db, print)}`,
  )
  if (mon.counters) facts.push(`${mon.counters * 10} damage`)
  const tools = mon.attached.filter((id) => isTool(db, state.cards[id]?.card))
  const other = mon.attached.filter((id) => !tools.includes(id))
  if (other.length) facts.push(itemsText(db, group(state, other)))
  if (tools.length)
    facts.push(
      `Tool: ${group(state, tools)
        .map((t) => `${itemsText(db, [t])}${unsupportedLabel(db, t.print)}`)
        .join(', ')}`,
    )
  if (mon.stack.length > 1)
    facts.push(`evolved from ${itemsText(db, group(state, mon.stack.slice(0, -1)))}`)
  facts.push(...conditionLabels(mon))
  if (v.abilityUsed.has(mon.stack[0])) facts.push('Ability used this turn')
  if (touched(v, [...mon.stack, ...mon.attached])) facts.push(v.hitText)
  return `${where}: ${facts.join(', ')}`
}

/** A board button's part in the by-hand tool picked, or the play: its class, its label's end, and its tap, which
 *  is `otherwise` where no tool takes it. */
export function tapOn(v: Viewer, place: Place, otherwise: () => void) {
  const { tap } = v
  if (!tap?.takes(place)) return { cls: false as const, label: '', onClick: otherwise }
  const text = tap.text(place)
  return {
    cls: tap.marks(place) && (tap.look === 'play' ? 'play-target' : 'by-hand-target'),
    label: text === null ? '' : `, tap: ${text}`,
    onClick: () => tap.use(place),
  }
}

export function touched(v: Viewer, ids: number[]): boolean {
  return v.focus !== null && ids.some((id) => v.focus!.touched.has(id))
}

/** The option among `ids` (a Pokémon's cards, a hand card) while the board asks a question. */
export function optionIn(v: Viewer, ids: number[]): number | undefined {
  return v.pick ? ids.find((id) => v.pick!.options.has(id)) : undefined
}

/** The close-up's Confirm for an option. */
export function confirmFor(v: Viewer, id: number): Confirm {
  return { confirmed: v.pick?.picked === id, onConfirm: () => v.pick?.confirm(id) }
}
