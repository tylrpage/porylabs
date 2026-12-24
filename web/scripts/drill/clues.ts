// Why an archetype question's answer is right: the fewest cards shown that rule out the other decks, in a
// sentence (docs/decklist-drilling.md, "What the first questions settle").

import { ENOUGH_ENTRIES } from './model.ts'

export interface Clue {
  /** As the page writes it. */
  name: string
  /** As the lists write it. */
  listName: string
  /** All of a clue's Energy counts as one card, so that no Energy shown makes a question harder (owner,
   *  2026-12-23). Set in mulligan questions only: no other question's hardness meets Energy. */
  isEnergy?: boolean
}

/** Cards settle it when the right decks hold this much of the lists that play them all, with every deck
 *  as likely as any other. */
const SETTLED = 0.9
/** Each right deck plays them all in this share of its lists. */
const PLAYED = 0.05
/** More cards than this together are no clue anyone could use. */
export const MOST_CLUES = 3
/** A deck some cards could also be from plays them in this share of its lists. */
const USUAL = 0.25
/** Cards more decks than this play say nothing, so they aren't mentioned. */
const NAMED = 3
/** Fewer cards will do when they point to a deck this nearly as much. */
const NEARLY = 0.7

export interface Settled {
  why: string
  /** The cards the why names. */
  clue: string[]
  /** How many cards the clue takes together, its Energy as one. */
  size: number
  /** 0 to 1: how far the card that says the most settles it by itself, or the Energy together. */
  alone: number
}

const percent = (x: number) => `${Math.round(100 * x)}%`
const all = (names: string[], word = 'and') =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} ${word} ${names.at(-1)}`

interface Lists {
  archetype: string
  right: boolean
  entries: number
  /** How much it counts for: less with few entries, as in the odds. */
  weight: number
  /** How many lists play every card of each set of the cards shown, a bit for each card. */
  playing: Int32Array
}

/** The share of the archetype's lists that play every card of the set. */
const share = ({ playing, entries }: Lists, set: number): number => playing[set] / entries

/** The copies in every list played, by archetype. */
export type ListsOf = Map<string, { counts: Record<string, number> }[]>
const known = new WeakMap<ListsOf, Map<string, Map<string, Uint8Array>>>()

/** Which of each archetype's lists play the card. Kept, since questions ask it of the same cards over and over. */
function playersOf(lists: ListsOf, listName: string): Map<string, Uint8Array> {
  const byCard = known.get(lists) ?? new Map<string, Map<string, Uint8Array>>()
  known.set(lists, byCard)
  let made = byCard.get(listName)
  if (!made) {
    made = new Map(
      [...lists].map(([name, all]) => [
        name,
        Uint8Array.from(all, ({ counts }) => (counts[listName] ? 1 : 0)),
      ]),
    )
    byCard.set(listName, made)
  }
  return made
}

/** How many of the archetype's lists play every card of each set of these, a bit for each card. */
export function playingOf(listNames: string[], archetype: string, lists: ListsOf): Int32Array {
  const having = listNames.map((name) => playersOf(lists, name).get(archetype)!)
  const playing = new Int32Array(1 << having.length)
  for (let l = 0; l < lists.get(archetype)!.length; l++) {
    let has = 0
    for (let c = 0; c < having.length; c++) has |= having[c][l] << c
    playing[has]++
  }
  // From the lists with exactly a set to those with at least it.
  for (let c = 0; c < having.length; c++)
    for (let set = 0; set < playing.length; set++)
      if (!(set & (1 << c))) playing[set] += playing[set | (1 << c)]
  return playing
}

/** Some of the cards shown, a bit for each. */
interface CardSet {
  set: number
  cards: number
  /** How many cards it counts as, its Energy as one. */
  size: number
}
const setsKnown = new Map<string, CardSet[]>()

/** The sets of so many cards that are few enough for a clue. Kept, since every question asks for them. */
export function setsOf(shown: number, energy: number): CardSet[] {
  const bits = (set: number) => set.toString(2).replaceAll('0', '').length
  const key = `${shown} ${energy}`
  let made = setsKnown.get(key)
  if (!made) {
    made = Array.from({ length: 1 << shown }, (_, set) => ({
      set,
      cards: bits(set),
      size: bits(set & ~energy) + (set & energy ? 1 : 0),
    })).filter((s) => s.cards > 0 && s.cards <= MOST_CLUES)
    setsKnown.set(key, made)
  }
  return made
}

/**
 * The why for these cards and the cards it names, or undefined when no few of them settle it. `right` are the right answers, likeliest first, and `choices` the archetypes
 * offered, if any: the others then need not be ruled out. `lists` has the copies of every list played.
 */
export function clueText(
  cards: Clue[],
  right: string[],
  choices: string[] | undefined,
  lists: ListsOf,
): Settled | undefined {
  const decks: Lists[] = [...lists]
    .filter(([name]) => right.includes(name) || !choices || choices.includes(name))
    .map(([archetype, entries]) => ({
      archetype,
      right: right.includes(archetype),
      entries: entries.length,
      weight: Math.min(entries.length / ENOUGH_ENTRIES, 1),
      playing: playingOf(
        cards.map((c) => c.listName),
        archetype,
        lists,
      ),
    }))
  const inside = decks.filter((d) => d.right)
  const outside = decks.filter((d) => !d.right)
  const held = (of: Lists[], set: number) =>
    of.reduce((sum, d) => sum + d.weight * share(d, set), 0)

  const energy = cards.reduce((set, { isEnergy }, i) => (isEnergy ? set | (1 << i) : set), 0)
  const sets = setsOf(cards.length, energy)
  const fits = (of: CardSet[]) =>
    of.map(({ set }) => {
      const own = held(inside, set)
      const others = held(outside, set)
      return { set, own, others, fit: own ? own / (own + others) : 0 }
    })
  const alone = Math.max(...fits(sets.filter((s) => s.size === 1)).map((c) => c.fit))
  for (let size = 1; size <= MOST_CLUES; size++)
    for (let count = size; count <= MOST_CLUES; count++) {
      const settling = fits(sets.filter((s) => s.size === size && s.cards === count))
        .filter(({ set, fit }) => fit >= SETTLED && inside.every((d) => share(d, set) >= PLAYED))
        .sort((a, b) => b.fit * b.own - a.fit * a.own)
      if (settling.length)
        return { ...sentences(settling[0].set, settling[0].others > 0), size, alone }
    }
  return undefined

  function sentences(set: number, nearly: boolean): Pick<Settled, 'why' | 'clue'> {
    const clue = cards.flatMap(({ name }, i) => (set & (1 << i) ? [{ name, bit: 1 << i }] : []))
    const names = all(clue.map((c) => c.name))
    const one = right.length === 1
    const total = inside.reduce((n, d) => n + d.entries, 0)
    const often = inside.reduce((n, d) => n + share(d, set) * d.entries, 0) / total
    const only = `${all(right)} ${one ? 'is' : 'are'} ${nearly ? 'nearly ' : ''}the only ${one ? 'deck that plays' : 'decks that play'}`
    const played =
      clue.length === 1 ? names : clue.length === 2 ? `both ${names}` : `${names} together`
    const main = `${choices ? 'Of these choices, ' : ''}${only} ${played} (${percent(often)} of ${one ? 'its' : 'their'} lists).`
    const found = clue.map((c) => c.name)
    if (clue.length === 1) return { why: main, clue: found }
    const could = others(clue.map((c) => c.bit)).map(({ cards: of, decks: from }) => {
      const pointing = all(of)
      return ` ${pointing} ${of.length > 1 ? 'together' : 'alone'} could be ${all(from, 'or')}.`
    })
    return { why: `${main}${could.join('')}`, clue: found }
  }

  /** The decks that usually play one of these cards of the clue, each with the cards shown that point to it
   *  most (owner, 2026-12-24). Decks the same cards point to are together. */
  function others(bits: number[]): { cards: string[]; decks: string[] }[] {
    const known = outside.filter((d) => d.entries >= ENOUGH_ENTRIES)
    const playersOf = (set: number) =>
      known.filter((d) => share(d, set) >= USUAL).sort((a, b) => share(b, set) - share(a, set))
    const tellsSome = (set: number) => {
      const players = playersOf(set).length
      return players <= NAMED && !(choices && known.length > 1 && players === known.length)
    }
    const named = new Set(
      bits.map(playersOf).flatMap((players) => (players.length <= NAMED ? players : [])),
    )
    const byCards = new Map<number, string[]>()
    for (const deck of named) {
      const pointing = sets
        .filter((s) => share(deck, s.set) >= USUAL && tellsSome(s.set))
        .map((s) => {
          const own = share(deck, s.set)
          return { ...s, points: (own * deck.weight * own) / held(outside, s.set) }
        })
      const most = Math.max(...pointing.map((s) => s.points))
      const [best] = pointing
        .filter((s) => s.points >= NEARLY * most)
        .sort((a, b) => a.cards - b.cards || b.points - a.points)
      if (best) byCards.set(best.set, [...(byCards.get(best.set) ?? []), deck.archetype])
    }
    return [...byCards].map(([set, from]) => ({
      cards: cards.flatMap(({ name }, i) => (set & (1 << i) ? [name] : [])),
      decks: from,
    }))
  }
}
