// The Move tool (docs/adding-plays.md, "The tools"): what a tap on the board picks up, and where
// a picked-up card goes. What the table can't hold is Rust's to refuse (game::move_by_hand).
import type { CardDb } from '../cards/db.ts'
import { findPokemon } from '../game/replay.ts'
import type { GameRecord, Knowledge, State } from '../game/solver.ts'
import type { Loc } from '../game/types/Loc'
import type { Taken } from '../game/types/Taken'
import type { ListItem, ListSection, Shown } from './context.ts'
import { cardName } from './steps.ts'

export type Pile =
  'hand' | 'deck' | 'discard' | 'lostZone' | 'prizes' | 'active' | 'bench' | 'stadium'

/** Somewhere on the board a tap can land. */
export type Place =
  /** A Pokémon in play, by its bottom card. */
  | { at: 'pokemon'; id: number }
  /** A card lying by itself. */
  | { at: 'card'; id: number; pile: 'hand' | 'stadium' }
  /** A pile, or an empty spot; the Stadium's is neither player's. */
  | { at: 'pile'; pile: Pile; player: number | null }

/** What tapping a Pokémon does with what's held. */
export type Onto = 'switch' | 'attached' | 'stack'

/** The card or Pokémon picked up. */
export interface Held {
  taken: Taken
  print: string | null
  owner: number
  /** The cards it could be any of, as nobody can tell them apart: an unknown one is named as one of
   *  them (docs/adding-plays.md, "Built: naming a card"). None for one from the deck's pool. */
  alike: number[]
  /** The pile it's from, to pick another from when that's tapped again. */
  from: Pile | null
  onto: Onto
  /** Its deck was tapped: the panel asks where in it. */
  askDeck: boolean
}

export const DECK_PLACES = [
  { label: 'On top', to: { zone: 'deckTop' } },
  { label: 'Shuffle in', to: { zone: 'deck' } },
  { label: 'On the bottom', to: { zone: 'deckBottom' } },
] as const satisfies { label: string; to: Loc }[]

const PILE_NAMES: Record<Pile, string> = {
  hand: 'hand',
  deck: 'deck',
  discard: 'discard pile',
  lostZone: 'Lost Zone',
  prizes: 'Prizes',
  active: 'Active Spot',
  bench: 'Bench',
  stadium: 'Stadium',
}

const printOf = (state: State, id: number) => state.cards[id]?.card ?? null

/** A single card picked up. A Pokémon card goes onto a Pokémon as its Evolution, any other is
 *  attached, until the player says otherwise. */
export function holdCard(
  db: CardDb,
  state: State,
  taken: Exclude<Taken, { from: 'pokemon' }>,
  from: Pile | null,
  // Only as much as the player knows: a prize's print may be in the record, not in their sight.
  print: string | null,
  alike: number[] = taken.from === 'deck' ? [] : [taken.card],
): Held {
  const owner = taken.from === 'deck' ? taken.player : state.cards[taken.card].owner
  const pokemon = print !== null && db.cardOfPrint(print)?.kind === 'pokemon'
  const onto = pokemon ? 'stack' : 'attached'
  return { taken, print, owner, alike, from, onto, askDeck: false }
}

/** A whole Pokémon picked up, by any card of it. */
export function holdPokemon(state: State, id: number): Held {
  const mon = findPokemon(state, id)!
  return {
    taken: { from: 'pokemon', card: mon.stack[0] },
    print: printOf(state, mon.stack[mon.stack.length - 1]),
    owner: state.cards[mon.stack[0]].owner,
    alike: [mon.stack[mon.stack.length - 1]],
    from: null,
    onto: 'switch',
    askDeck: false,
  }
}

/** The held cards the board shows, for their outline. */
export function heldIds(state: State, held: Held): Set<number> {
  if (held.taken.from === 'deck') return new Set()
  if (held.taken.from === 'card') return new Set([held.taken.card])
  const mon = findPokemon(state, held.taken.card)
  return new Set(mon ? [...mon.stack, ...mon.attached] : [])
}

export type Tapped =
  | { do: 'hold'; held: Held | null }
  /** A pile's cards, to pick one. */
  | { do: 'list'; pile: Pile; player: number }
  | { do: 'askDeck' }
  | { do: 'move'; taken: Taken; to: Loc }
  | { do: 'nothing'; why: string }

/** What a tap on `place` does. */
export function tapped(db: CardDb, state: State, held: Held | null, place: Place): Tapped {
  if (!held) {
    if (place.at === 'pokemon') return { do: 'hold', held: holdPokemon(state, place.id) }
    if (place.at === 'card')
      return {
        do: 'hold',
        held: holdCard(
          db,
          state,
          { from: 'card', card: place.id },
          place.pile,
          printOf(state, place.id),
        ),
      }
    if (place.player === null || pileSize(state, place.pile, place.player) === 0)
      return { do: 'nothing', why: `No card in the ${PILE_NAMES[place.pile]} to move` }
    return { do: 'list', pile: place.pile, player: place.player }
  }
  const { taken } = held
  if (place.at !== 'pile' && heldIds(state, held).has(place.id) && taken.from !== 'deck') {
    // An attached card held: its Pokémon is a place to go (from Energy to Evolution), not itself.
    if (place.at === 'card' || taken.from === 'pokemon') return { do: 'hold', held: null }
  }
  if (place.at === 'pokemon') {
    if (held.onto !== 'switch') return { do: 'move', taken, to: { zone: held.onto, on: place.id } }
    const { active } = state.players[held.owner]
    const other = findPokemon(state, place.id)!
    const mine = state.players[held.owner].bench.includes(other)
    if (taken.from === 'pokemon' && active && active.stack[0] === place.id)
      return { do: 'move', taken, to: { zone: 'active' } }
    if (taken.from === 'pokemon' && mine && active?.stack[0] === taken.card)
      return { do: 'move', taken: { from: 'pokemon', card: place.id }, to: { zone: 'active' } }
    return {
      do: 'nothing',
      why: 'Pick Evolve or Attach to put it on that Pokémon',
    }
  }
  const pile = place.pile
  if (place.at === 'card') {
    // Another card of the pile it's from: that one instead.
    if (held.from === pile) return tapped(db, state, null, place)
    if (pile === 'hand' && state.cards[place.id].owner !== held.owner) return NOT_THEIRS
    return { do: 'move', taken, to: { zone: pile } }
  }
  if (place.player !== null && place.player !== held.owner) return NOT_THEIRS
  if (pile === 'deck') return { do: 'askDeck' }
  if (held.from === pile && pile !== 'stadium') return { do: 'list', pile, player: held.owner }
  return { do: 'move', taken, to: { zone: pile } }
}

const NOT_THEIRS: Tapped = { do: 'nothing', why: 'Cards only go to their owner’s side' }

/** What a tap does, for a button's label. */
export function tapText(db: CardDb, held: Held | null, does: Tapped): string | null {
  switch (does.do) {
    case 'hold':
      return does.held ? 'pick it up' : 'put it down'
    case 'list':
      return 'pick a card from it'
    case 'askDeck':
    case 'move':
      return `move ${cardName(db, held?.print ?? null)} here`
    case 'nothing':
      return null
  }
}

function pileSize(state: State, pile: Pile, player: number): number {
  const p = state.players[player]
  if (pile === 'deck') return p.deck.count + p.deck.top.length + p.deck.bottom.length
  if (pile === 'active' || pile === 'bench' || pile === 'stadium') return 0
  return p[pile].length
}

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

/** A pile's cards to pick one from: only what the viewer knows of them, the rest as unknown. */
export function pickList(
  db: CardDb,
  record: GameRecord,
  state: State,
  knowledge: Knowledge | null,
  pile: Pile,
  player: number,
  hold: (held: Held) => void,
): { title: string; sections: ListSection[] } {
  const p = state.players[player]
  const known = knowledge?.players[player]
  const pickId = (id: number, print: string | null) => () =>
    hold(holdCard(db, state, { from: 'card', card: id }, pile, print))
  const title = `Move a card from the ${PILE_NAMES[pile]}`
  if (pile !== 'deck') {
    const ids =
      pile === 'hand' || pile === 'prizes' ? p[pile] : pile === 'lostZone' ? p.lostZone : p.discard
    const newest = pile === 'discard' || pile === 'lostZone' ? [...ids].reverse() : ids
    const print = (id: number) =>
      pile === 'prizes' && known
        ? (known.prizes.find((c) => c.id === id)?.card ?? null)
        : printOf(state, id)
    // One entry for the same cards: any of them is as good as another.
    // But for unknown ones their own player can tell apart, by when they came off the deck.
    const theirs = record.viewpoint === 'all' || record.viewpoint === player
    const came = theirs ? cameOff(record) : null
    const same = new Map<string, { card: string | null; alike: number[] }>()
    for (const id of newest) {
      const card = print(id)
      const key = card ?? `unknown ${came?.get(id) ?? ''}`
      const group = same.get(key)
      if (group) group.alike.push(id)
      else same.set(key, { card, alike: [id] })
    }
    const items = [...same.values()].map(({ card, alike }) => ({
      print: card,
      count: alike.length,
      pick: () => hold(holdCard(db, state, { from: 'card', card: alike[0] }, pile, card, alike)),
    }))
    return { title, sections: [{ items }] }
  }
  const { deck } = p
  const one = (id: number): ListItem => ({
    print: printOf(state, id),
    count: 1,
    pick: pickId(id, printOf(state, id)),
  })
  const pool = (contents: [string, number][]): ListItem[] =>
    contents.map(([print, count]) => ({
      print,
      count,
      pick: () => hold(holdCard(db, state, { from: 'deck', player, print }, 'deck', print)),
    }))
  const own = known?.ownDeck
  const between: ListSection[] = own
    ? [
        { label: 'In the deck', items: pool(own.knownInDeck) },
        { label: 'Not seen yet: in the deck or the prizes', items: pool(own.notSeenYet) },
      ]
    : known?.opponentDeck
      ? [{ label: 'In their deck or hand', items: pool(known.opponentDeck.inDeckOrHand) }]
      : [{ label: 'In the deck', items: pool(deck.contents ?? []) }]
  // A deck whose cards the record doesn't know can still lose one nobody saw.
  if (!deck.contents && deck.count > 0)
    between.push({
      label: 'A card not known',
      items: [
        {
          print: null,
          count: deck.count,
          pick: () => hold(holdCard(db, state, { from: 'deck', player }, 'deck', null)),
        },
      ],
    })
  const sections: ListSection[] = [
    { label: 'Top (top first)', items: deck.top.map(one) },
    ...between,
    { label: 'Bottom', items: deck.bottom.map(one) },
  ]
  return { title, sections: sections.filter((s) => s.items.length > 0) }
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

/** The cards of a held Pokémon, to take one off it: its Evolutions newest first, then what's
 *  attached. */
export function cardsOn(
  db: CardDb,
  state: State,
  pokemon: number,
  hold: (held: Held) => void,
): { title: string; sections: ListSection[] } {
  const mon = findPokemon(state, pokemon)!
  const items = (ids: number[]): ListItem[] =>
    ids.map((id) => ({
      print: printOf(state, id),
      count: 1,
      pick: () => hold(holdCard(db, state, { from: 'card', card: id }, null, printOf(state, id))),
    }))
  const sections: ListSection[] = [
    { label: 'Pokémon', items: items([...mon.stack].reverse()) },
    { label: 'Attached', items: items(mon.attached) },
  ]
  return { title: 'Cards on it', sections: sections.filter((s) => s.items.length > 0) }
}
