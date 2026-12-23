// How one card in a deck shifts how many copies of another it plays, within an archetype: what a count
// question's why adds (docs/decklist-drilling.md, "What the first questions settle"). Found in the older
// distinct lists, and kept only when newer lists bear it out, as deck facts are.

import type { CardDb } from '../../src/cards/db.ts'
import type { Card } from '../../src/cards/types.ts'
import { countsByName, type SavedList } from '../decklists/standings.ts'
import {
  countsText,
  kindsOf,
  MOST_CARD_COUNTS,
  MOST_ENERGY_COUNTS,
  percent,
  rightCounts,
  spreadOf,
} from './counts.ts'
import { distinct, evolvesInto, type FactTopic, hiddenBeside } from './facts.ts'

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
  /** The card that shifts the count, and its name as the lists write it. */
  card: Card
  given: string
  /** Whether lists with it play more. */
  more: boolean
  why: string
}

type Counts = Record<string, number>

export interface ShiftEntry {
  list: SavedList
  newer: boolean
}

/** Finds what shifts how many copies of a name, as the lists write it, these lists play: the most first. */
export function shiftFinder(entries: ShiftEntry[], db: CardDb): (name: string) => CountShift[] {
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
  const givens = [...new Set(older.flatMap((c) => Object.keys(c)))].sort()
  return (name) => shiftsOf(name, givens, { older, newer, played }, db)
}

function shiftsOf(
  name: string,
  givens: string[],
  { older, newer, played }: { older: Counts[]; newer: Counts[]; played: Counts[] },
  db: CardDb,
): CountShift[] {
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

  const found = givens.flatMap((given) => {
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
          given,
          more: by > 0,
          why: `Decks with ${card.name} play ${by > 0 ? 'more' : 'fewer'}: ${play(true)} ${copies}. Without ${card.name}, ${play(false)} ${copies}.`,
        }
      })
  )
}

/** Cards in nearly the same lists shift a count as one: this share of the lists with either have both. */
const SAME_LISTS = 0.8

const mostPlayedIn = (copies: number[]) =>
  spreadOf(copies).reduce((a, b) => (b.share > a.share ? b : a)).count

/**
 * What an archetype's shifts let a count question ask, from all its lists: a card played either way, where
 * the count most lists play is wrong beside the card that shifts it. Of cards that come together, only the
 * one that shifts it most.
 */
export function shiftTopics(archetype: string, entries: ShiftEntry[], db: CardDb): FactTopic[] {
  const shiftsFor = shiftFinder(entries, db)
  const lists = entries.map((e) => e.list)
  const counts = lists.map((l) => countsByName(l.cards))
  const names = [...new Set(counts.flatMap((c) => Object.keys(c)))].sort()
  const together = (a: string, b: string) => {
    const either = counts.filter((c) => c[a] || c[b])
    return either.filter((c) => c[a] && c[b]).length >= SAME_LISTS * either.length
  }
  return names.flatMap((name) => {
    const [counted] = db.cardsByName(name)
    if (!counted) return []
    const usual = mostPlayedIn(counts.map((c) => c[name] ?? 0))
    if (usual === 0) return []
    const kinds = kindsOf(name, lists, db).shown
    const widest =
      counted.kind === 'energy' && counted.basic ? MOST_ENERGY_COUNTS : MOST_CARD_COUNTS
    const kept: string[] = []
    return shiftsFor(name).flatMap(({ card, given, more }): FactTopic[] => {
      const copies = (having: boolean) =>
        counts.filter((c) => (c[given] ?? 0) > 0 === having).map((c) => c[name] ?? 0)
      const spread = copies(true)
      const right = rightCounts(spread, widest)
      if (!right || right.counts[0] === 0 || right.counts.includes(usual)) return []
      if (kept.some((k) => together(k, given))) return []
      kept.push(given)
      const lacking = copies(false)
      const same = lacking.filter((n) => right.counts.includes(n)).length / lacking.length
      const exactly = right.counts.length === 1 ? 'exactly ' : ''
      return [
        {
          isGiven: (c) => db.cardsByName(given).includes(c),
          otherCard: card.name,
          card: counted.name,
          oneKind: false,
          kinds,
          answers: right.counts,
          why: `Most ${archetype} decks play ${usual} ${counted.name}, but those with ${card.name} play ${more ? 'more' : 'fewer'}: ${percent(right.share)} play ${exactly}${countsText(right.counts)}. Without ${card.name}, ${percent(same)} play ${exactly}${countsText(right.counts)}.`,
          spread: spreadOf(spread),
          hides: hiddenBeside(counted, undefined, db),
          ownCount: (list) => {
            const own = countsByName(list.cards)
            return own[given] ? (own[name] ?? 0) : undefined
          },
        },
      ]
    })
  })
}
