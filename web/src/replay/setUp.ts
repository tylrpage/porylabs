// Placing cards on a set-up board (docs/adding-plays.md, "Set-up boards"): what a tapped place holds,
// what can be put there, and the placed cards after each pick. What the table can't hold is Rust's to
// refuse (game::place_cards).
import type { CardDb } from '../cards/db.ts'
import { BLANK } from '../cards/ids.ts'
import type { Card } from '../cards/types.ts'
import { sortEntries } from '../deck/order.ts'
import type { BoardFact } from '../game/replay.ts'
import type { GameRecord, State } from '../game/solver.ts'
import type { Loc } from '../game/types/Loc'
import type { Placed } from '../game/types/Placed'
import type { Place } from './moving.ts'

/** Where a tap puts cards: a player's pile or spot, or a Pokémon (by its bottom card). */
export type Spot =
  | { at: 'pile'; zone: PlacePile; player: number }
  | { at: 'stadium' }
  | { at: 'pokemon'; id: number }
  /** A deck typed with no decklist. */
  | { at: 'deck'; player: number }

/** Whether the player's deck was typed for a set-up board, with no decklist (Rust `game::type_deck`). */
export const isTyped = (record: GameRecord, player: number) =>
  record.start.players[player].deck.typed === true

/** Whether it can still change: Rust refuses once the record has another line. */
export const canType = (record: GameRecord, player: number) =>
  isTyped(record, player) && record.nodes.length === 1

/** The cards named in a typed deck, and its size. `placed`: how many more were put on its top or bottom. */
export function typedDeck(
  state: State,
  player: number,
): { cards: [print: string, count: number][]; size: number; placed: number } {
  const { contents, count, top, bottom } = state.players[player].deck
  const placed = top.length + bottom.length
  return {
    cards: (contents ?? []).filter(([print]) => print !== BLANK),
    size: count + placed,
    placed,
  }
}

/** A spot of the board, where cards are placed one by one. */
export type PlaceSpot = Exclude<Spot, { at: 'deck' }>

export type PlacePile = 'active' | 'bench' | 'hand' | 'discard' | 'lostZone' | 'prizes'

/** The place tapped, or null where nothing is put: a card not placed is in the deck or the prizes, unless
 *  the deck can be typed. */
export function spotAt(
  record: GameRecord,
  state: State,
  placed: readonly Placed[],
  place: Place,
): Spot | null {
  const owner = (id: number) => state.cards[id].owner
  if (place.at === 'pokemon')
    // The placeholder isn't one of the placed cards: it stands for the empty Active Spot.
    return placed.some((p) => p.id === place.id)
      ? { at: 'pokemon', id: place.id }
      : { at: 'pile', zone: 'active', player: owner(place.id) }
  if (place.at === 'card')
    return place.pile === 'stadium'
      ? { at: 'stadium' }
      : { at: 'pile', zone: 'hand', player: owner(place.id) }
  if (place.pile === 'stadium') return { at: 'stadium' }
  if (place.player === null) return null
  if (place.pile === 'deck')
    return canType(record, place.player) ? { at: 'deck', player: place.player } : null
  return { at: 'pile', zone: place.pile, player: place.player }
}

const onIt = (p: Placed) => ('on' in p.to ? p.to.on : null)

/** The cards at a spot; a Pokémon's: its own card, then its Evolutions and what is attached. */
export function placedAt(placed: readonly Placed[], spot: PlaceSpot): Placed[] {
  if (spot.at === 'pokemon') return placed.filter((p) => p.id === spot.id || onIt(p) === spot.id)
  if (spot.at === 'stadium') return placed.filter((p) => p.to.zone === 'stadium')
  return placed.filter((p) => p.to.zone === spot.zone && p.player === spot.player)
}

/** Whose card goes there; null: either player's (the Stadium). */
export function spotOwner(placed: readonly Placed[], spot: PlaceSpot): number | null {
  if (spot.at === 'stadium') return null
  return spot.at === 'pile' ? spot.player : (placed.find((p) => p.id === spot.id)?.player ?? null)
}

/** Whether a card can be put into play as a Pokémon: some Items say so ("as if it were a …"). */
const playsAsPokemon = (card: Card) =>
  card.kind === 'pokemon' ||
  (card.kind === 'trainer' && card.rules.some((rule) => /as if it were a/.test(rule)))

/** Whether the kind of card goes to that spot. */
export function fits(card: Card, spot: PlaceSpot): boolean {
  if (spot.at === 'stadium') return card.kind === 'trainer' && card.trainer === 'Stadium'
  if (spot.at === 'pokemon')
    return (
      card.kind === 'energy' ||
      (card.kind === 'pokemon' && card.stage !== 'Basic') ||
      (card.kind === 'trainer' && card.trainer === 'Pokémon Tool')
    )
  return spot.zone === 'active' || spot.zone === 'bench' ? playsAsPokemon(card) : true
}

/** The cards of the player's discard pile a board's fact can be about, by print and id. Copies are alike:
 *  one of each. */
export function couldBe(
  db: CardDb,
  placed: readonly Placed[],
  player: number,
  fact: BoardFact,
): [print: string, id: number][] {
  const ids = new Map<string, number>()
  for (const { id, card: print, player: owner, to } of placed) {
    if (print === undefined || owner !== player || to.zone !== 'discard' || ids.has(print)) continue
    const card = db.cardOfPrint(print)
    const isSupporter = card?.kind === 'trainer' && card.trainer === 'Supporter'
    if (card && (fact === 'supporterPlayed' ? isSupporter : playsAsPokemon(card)))
      ids.set(print, id)
  }
  return [...ids]
}

/** The decklist's cards that fit the spot, each with the copies not placed yet, in the site's order. */
export function leftToPlace(
  db: CardDb,
  record: GameRecord,
  placed: readonly Placed[],
  player: number,
  spot: PlaceSpot,
): [print: string, count: number][] {
  const decklist = record.start.players[player].deck.contents ?? []
  const entries = decklist.flatMap(([print, listed]) => {
    const card = db.cardOfPrint(print)
    const used = placed.filter((p) => p.player === player && p.card === print).length
    return card && fits(card, spot) && listed > used ? [{ print, card, count: listed - used }] : []
  })
  return sortEntries(entries, db).map((e) => [e.print, e.count])
}

/** Whether the player can put a blank card in that pile of theirs: any number, or what the record has left
 *  once its deck can't change. */
export function blankFits(
  record: GameRecord,
  placed: readonly Placed[],
  player: number,
  spot: Spot,
): boolean {
  if (spot.at !== 'pile' || spot.player !== player || !isTyped(record, player)) return false
  if (spot.zone !== 'hand' && spot.zone !== 'discard' && spot.zone !== 'lostZone') return false
  const listed = record.start.players[player].deck.contents?.find(([print]) => print === BLANK)
  const used = placed.filter((p) => p.player === player && p.card === BLANK).length
  return canType(record, player) || (listed?.[1] ?? 0) > used
}

/** What a placed Prize card shows as: a blank one is one nobody named. */
export const shownPrint = (p: Placed): string | null =>
  p.card === undefined || (p.card === BLANK && p.to.zone === 'prizes') ? null : p.card

const isUnknownPrize = (p: Placed, player: number) =>
  p.to.zone === 'prizes' && p.player === player && shownPrint(p) === null

/** `placed` with one more card at the spot, numbered `id`. A known Prize card is one of those that were unknown. */
export function put(
  db: CardDb,
  placed: readonly Placed[],
  spot: PlaceSpot,
  player: number,
  print: string | null,
  id: number,
): Placed[] {
  const pokemon = print !== null && db.cardOfPrint(print)?.kind === 'pokemon'
  const to: Placed['to'] =
    spot.at === 'pokemon'
      ? { zone: pokemon ? 'stack' : 'attached', on: spot.id }
      : { zone: spot.at === 'stadium' ? 'stadium' : spot.zone }
  if (print === null) return [...placed, { id, player, to }]
  const unknown = to.zone === 'prizes' ? placed.findIndex((p) => isUnknownPrize(p, player)) : -1
  return [...placed.filter((_, i) => i !== unknown), { id, player, card: print, to }]
}

/** `placed` without that card, and without all that is on it. A known Prize card is unknown again. */
export function takeOff(placed: readonly Placed[], id: number): Placed[] {
  return placed.flatMap((p) => {
    if (p.id === id && p.to.zone === 'prizes' && shownPrint(p) !== null)
      return [{ id, player: p.player, to: p.to }]
    return p.id === id || onIt(p) === id ? [] : [p]
  })
}

/** `placed` with that Pokémon in the other of the Active Spot and the Bench; one already in the Active
 *  Spot switches with it. Special Conditions don't go to the Bench. */
export function switchSpot(placed: readonly Placed[], id: number): Placed[] {
  const mon = placed.find((p) => p.id === id)!
  const to = mon.to.zone === 'active' ? 'bench' : 'active'
  return placed.map((p) => {
    const active = p.player === mon.player && p.to.zone === 'active'
    if (p.id !== id && !(to === 'active' && active)) return p
    const { conditions: _, ...rest } = p
    return { ...rest, to: { zone: p.id === id ? to : 'bench' } }
  })
}

const SPOT_NAMES: Record<PlacePile, string> = {
  active: 'Active Spot',
  bench: 'Bench',
  hand: 'hand',
  discard: 'discard pile',
  lostZone: 'Lost Zone',
  prizes: 'Prizes',
} satisfies Partial<Record<Loc['zone'], string>>

/** "Your Bench", "Opponent's Prizes", "Stadium". */
export function spotName(spot: Exclude<Spot, { at: 'pokemon' | 'deck' }>, you: number): string {
  if (spot.at === 'stadium') return 'Stadium'
  return `${spot.player === you ? 'Your' : "Opponent's"} ${SPOT_NAMES[spot.zone]}`
}
