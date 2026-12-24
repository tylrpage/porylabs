// Why a deck the player picked is wrong: the fewest cards shown that don't fit it, against the likeliest
// right one, as shares to save with the question and as the line the page shows
// (docs/decklist-drilling.md, "What the first questions settle").

import { type ListsOf, MOST_CLUES, playingOf, setsOf } from './clues.ts'
import { shareText } from './distribution.ts'

/** An archetype can be picked, offered or right from this many entries. */
export const PICKABLE_ENTRIES = 20

/**
 * The cards that don't fit a deck, by their places among the cards shown, then the shares of lists that
 * play them, in percent: the deck's own and the right one's, for each card in turn, or once for two or
 * three cards when it plays them but rarely together.
 */
export type Misfits = [places: number[], shares: number[]]

/** The deck plays them at most this much as often as the right one, which rules it out, */
const RULED_OUT = 1 / 9
/** or which is still much less. */
const MUCH_LESS = 1 / 4
/** The right deck plays them in this share of its lists, while any cards do: fewer show little. */
const USUAL = 0.25

/** Whole percents, but for a share that would round to none. */
const inPercent = (share: number) => (share > 0 && share < 0.005 ? 0.4 : Math.round(100 * share))

/** What doesn't fit each of the decks picked, the right one likelier to play it. One the cards shown
 *  say nothing against is left out. `cards` are named as the lists write them. */
export function misfitsOf(
  cards: string[],
  right: string,
  picked: string[],
  lists: ListsOf,
): Record<string, Misfits> {
  const sharesOf = (archetype: string) => {
    const entries = lists.get(archetype)!.length
    return Array.from(playingOf(cards, archetype, lists), (n) => n / entries)
  }
  const ours = sharesOf(right)
  const sets = setsOf(cards.length, 0)
  const placesOf = (set: number) => cards.flatMap((_, i) => (set & (1 << i) ? [i] : []))

  const against = (theirs: number[]): Misfits | undefined => {
    const less = (set: number, most: number) =>
      ours[set] >= USUAL && theirs[set] <= most * ours[set]
    const gap = (set: number) => ours[set] - theirs[set]
    /** Of the sets with the fewest cards that will do, the one the two decks differ most in. */
    const fewest = (does: (set: number) => boolean, most = MOST_CLUES) => {
      for (let size = 1; size <= most; size++) {
        const [best] = sets
          .filter((s) => s.cards === size && does(s.set))
          .sort((a, b) => gap(b.set) - gap(a.set))
        if (best) return best.set
      }
      return undefined
    }
    const eachLess = (set: number) => placesOf(set).every((i) => less(1 << i, MUCH_LESS))
    const single =
      fewest((s) => less(s, RULED_OUT) && eachLess(s)) ?? fewest((s) => less(s, MUCH_LESS), 1)
    const set =
      single ??
      fewest((s) => less(s, RULED_OUT)) ??
      fewest((s) => less(s, MUCH_LESS)) ??
      // Only a card few of the right deck's lists play, or one the other plays somewhat less.
      fewest((s) => gap(s) > 0 && theirs[s] <= MUCH_LESS * ours[s]) ??
      sets.map((s) => s.set).sort((a, b) => gap(b) - gap(a))[0]
    if (gap(set) <= 0) return undefined
    const percents = (s: number) => [inPercent(theirs[s]), inPercent(ours[s])]
    if (single === undefined) return [placesOf(set), percents(set)]
    const told = placesOf(set).sort((a, b) => gap(1 << b) - gap(1 << a))
    return [told, told.flatMap((i) => percents(1 << i))]
  }
  return Object.fromEntries(
    picked.flatMap((archetype) => {
      const made = against(sharesOf(archetype))
      return made ? [[archetype, made]] : []
    }),
  )
}

/** The line under the why. `names` are of the cards shown, in their order, and `right` is the likeliest
 *  right answer. */
export function misfitText(
  picked: string,
  right: string,
  names: string[],
  [places, shares]: Misfits,
): string {
  const share = (percent: number) => (percent ? shareText(percent / 100) : 'none')
  const cards = places.map((i) => names[i])
  const [theirs, ours] = shares
  const start = `Not ${picked}: ${share(theirs)} of its lists play`
  const against = `(${shareText(ours / 100)} of ${right} lists do)`
  if (shares.length === 2) {
    const played =
      cards.length === 1
        ? cards[0]
        : cards.length === 2
          ? `both ${cards.join(' and ')}`
          : `${cards.slice(0, -1).join(', ')} and ${cards.at(-1)} together`
    return `${start} ${played} ${against}.`
  }
  const more = cards
    .slice(1)
    .map(
      (card, i) =>
        `${share(shares[2 * i + 2])} play ${card} (${shareText(shares[2 * i + 3] / 100)})`,
    )
  const last = more.pop()!
  return `${[`${start} ${cards[0]} ${against}`, ...more].join(', ')}, and ${last}.`
}
