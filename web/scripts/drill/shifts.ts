// How one card in a deck shifts how many copies of another it plays, within an archetype: what a count
// question's why adds (docs/decklist-drilling.md, "What the first questions settle"). Found in the older
// distinct lists, and kept only when newer lists bear it out, as deck facts are.

import type { CardDb } from '../../src/cards/db.ts'
import type { Card } from '../../src/cards/types.ts'
import { countsByName, type SavedList } from '../decklists/standings.ts'
import { percent } from './counts.ts'
import { distinct, evolvesInto } from './facts.ts'

/** The share of lists that play some number of copies or more moves this far with the card, */
const MOVES = 0.25
/** and still this far the same way in newer lists. */
const STILL_MOVES = 0.15
/** Different older lists with the card, and without it. */
const ENOUGH_LISTS = 15
/** Different newer lists with it, and without it. */
const ENOUGH_NEWER = 5
/** A card in more of the lists than this is what the deck usually plays, so it explains nothing. */
const STAPLE = 0.8
const ROUNDING = 1e-9

export interface CountShift {
  /** The card that shifts the count. */
  card: Card
  why: string
}

type Counts = Record<string, number>

/** What shifts how many copies of `name`, as the lists write it, these lists play: the most first. */
export function shiftsOf(
  name: string,
  entries: { list: SavedList; newer: boolean }[],
  db: CardDb,
): CountShift[] {
  const of = (newer: boolean) =>
    distinct(
      entries.filter((e) => e.newer === newer).map((e) => e.list),
      db,
    )
  const olderLists = of(false)
  const older = [...olderLists.values()].map((l) => countsByName(l.cards))
  // A newer copy of an older list is no new evidence.
  const newer = [...of(true)]
    .filter(([key]) => !olderLists.has(key))
    .map(([, l]) => countsByName(l.cards))
  const played = entries.map((e) => countsByName(e.list.cards))
  const counted = db.cardsByName(name)[0]
  if (!counted) return []

  const mostPlayed = Math.max(0, ...played.map((c) => c[name] ?? 0))
  const most = Math.max(0, ...older.map((c) => c[name] ?? 0))
  const share = (lists: Counts[], least: number) =>
    lists.filter((c) => (c[name] ?? 0) >= least).length / lists.length
  const split = (lists: Counts[], given: string) => Map.groupBy(lists, (c) => (c[given] ?? 0) > 0)
  /** How much more often lists with the card play this many or more. */
  const moved = (lists: Counts[], given: string, least: number, enough: number) => {
    const by = split(lists, given)
    const [having, lacking] = [by.get(true) ?? [], by.get(false) ?? []]
    if (having.length < enough || lacking.length < enough) return 0
    return share(having, least) - share(lacking, least)
  }

  const found = [...new Set(older.flatMap((c) => Object.keys(c)))].sort().flatMap((given) => {
    const card = db.cardsByName(given)[0]
    if (!card || given === name) return []
    if (played.filter((c) => c[given]).length > STAPLE * played.length) return []
    // A deck plays one ACE SPEC at most, which everyone knows (owner, 2026-12-22).
    if (card.aceSpec && counted.aceSpec) return []
    if (evolvesInto(card, counted.name, db) || evolvesInto(counted, card.name, db)) return []
    let least = 1
    let by = 0
    for (let n = 1; n <= most; n++) {
      const d = moved(older, given, n, ENOUGH_LISTS)
      if (Math.abs(d) > Math.abs(by)) [least, by] = [n, d]
    }
    if (Math.abs(by) < MOVES - ROUNDING) return []
    if (moved(newer, given, least, ENOUGH_NEWER) * Math.sign(by) < STILL_MOVES - ROUNDING) return []
    return [{ given, card, least, by }]
  })
  return (
    found
      // An evolution line is told by its last Pokémon.
      .filter(({ card }) => !found.some((f) => evolvesInto(f.card, card.name, db)))
      .sort((a, b) => Math.abs(b.by) - Math.abs(a.by))
      .map(({ given, card, least, by }) => {
        const halves = split(played, given)
        const play = (having: boolean) => {
          const more = share(halves.get(having)!, least)
          return percent(by > 0 ? more : 1 - more)
        }
        const copies =
          by > 0
            ? least === 1
              ? 'play it'
              : `play ${least}${least < mostPlayed ? ' or more' : ''}`
            : least === 1
              ? 'play none'
              : `play ${least - 1}${least > 2 ? ' or fewer' : ' or none'}`
        return {
          card,
          why: `Lists with ${card.name} play ${by > 0 ? 'more' : 'fewer'}: ${play(true)} ${copies}, against ${play(false)} without it.`,
        }
      })
  )
}
