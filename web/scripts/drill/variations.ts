// Which variation of a deck this is, from the cards shown: a count question about a card that one variation of
// a deck plays, where a card shown says it is another one, so the answer is 0 (owner, 2026-12-24). Mega Rayquaza with
// Ethan's Ho-Oh ex plays no Area Zero Underdepths. A variation can be a named variant too: Lucario with Hariyama
// plays no Dudunsparce, which Mega Lucario does.
//
// A deck fact says what a card does to the odds of all the deck's lists. This compares the lists with it to
// those without, so a card that most lists play can say something too.

import type { CardDb } from '../../src/cards/db.ts'
import type { Card } from '../../src/cards/types.ts'
import { countsByName } from '../decklists/standings.ts'
import { kindsOf, MOST_CARD_COUNTS, percent, rightCounts, spreadOf } from './counts.ts'
import { distinct, evolvesInto, type FactTopic, hiddenBeside, RARELY } from './facts.ts'
import type { ShiftEntry } from './shifts.ts'

/** The lists without the card shown play the one asked about in this share, or more, */
const COMMON = 0.5
/** and this share of them all do: else no one would expect it. */
const EXPECTED = 0.1
/** Different older lists with the card shown, and without it. */
const ENOUGH_LISTS = 15
/** Different newer lists with it, and without it. */
const ENOUGH_NEWER = 5
/** Of the newer lists with it, at most this share play the other, */
const STILL_RARELY = 0.2
/** and those without it do this much more. */
const STILL_MORE = 0.2
const ROUNDING = 1e-9

/** What `named`, whose lists these are, lets be asked: a card rare beside another, and common without it. */
export function variationTopics(named: string, entries: ShiftEntry[], db: CardDb): FactTopic[] {
  const of = (newer: boolean) =>
    distinct(
      entries.filter((e) => e.newer === newer).map((e) => e.list),
      db,
    )
  const olderLists = of(false)
  const names = (l: ShiftEntry['list']) => new Set(l.cards.map((c) => c.name))
  const older = [...olderLists.values()].map(names)
  // A newer copy of an older list is no new evidence.
  const newer = [...of(true)].filter(([key]) => !olderLists.has(key)).map(([, l]) => names(l))
  const lists = entries.map((e) => e.list)
  const played = lists.map((l) => countsByName(l.cards))

  const share = (all: Set<string>[], name: string) =>
    all.filter((p) => p.has(name)).length / all.length
  const split = (all: Set<string>[], given: string) => {
    const by = Map.groupBy(all, (p) => p.has(given))
    return { having: by.get(true) ?? [], lacking: by.get(false) ?? [] }
  }
  const cards = [...new Set(older.flatMap((p) => [...p]))].sort().flatMap((name) => {
    const [card] = db.cardsByName(name)
    return card ? [{ name, card }] : []
  })
  const expected = cards.filter((c) => share(older, c.name) >= EXPECTED - ROUNDING)

  const found = cards.flatMap((given) => {
    const { having, lacking } = split(older, given.name)
    if (having.length < ENOUGH_LISTS || lacking.length < ENOUGH_LISTS) return []
    const lately = split(newer, given.name)
    if (lately.having.length < ENOUGH_NEWER || lately.lacking.length < ENOUGH_NEWER) return []
    return expected.flatMap((asked) => {
      if (asked.name === given.name || (asked.card.aceSpec && given.card.aceSpec)) return []
      if (evolvesInto(asked.card, given.card.name, db)) return []
      if (evolvesInto(given.card, asked.card.name, db)) return []
      if (share(having, asked.name) > RARELY + ROUNDING) return []
      if (share(lacking, asked.name) < COMMON - ROUNDING) return []
      const still = share(lately.having, asked.name)
      if (still > STILL_RARELY + ROUNDING) return []
      if (share(lately.lacking, asked.name) - still < STILL_MORE - ROUNDING) return []
      return [{ given, asked }]
    })
  })
  // An evolution line is told by its last Pokémon, on either side.
  const isLast = (card: Card, rivals: Card[]) => !rivals.some((r) => evolvesInto(r, card.name, db))
  const told = found.filter(
    ({ given, asked }) =>
      isLast(
        given.card,
        found.filter((f) => f.asked === asked).map((f) => f.given.card),
      ) &&
      isLast(
        asked.card,
        found.filter((f) => f.given === given).map((f) => f.asked.card),
      ),
  )
  return told.flatMap(({ given, asked }): FactTopic[] => {
    const copies = (having: boolean) =>
      played.filter((c) => given.name in c === having).map((c) => c[asked.name] ?? 0)
    const [beside, without] = [copies(true), copies(false)]
    // As rare in every list played, copied ones each time.
    if (rightCounts(beside, MOST_CARD_COUNTS)?.counts[0] !== 0) return []
    const plays = (all: number[]) => percent(all.filter((n) => n > 0).length / all.length)
    return [
      {
        isGiven: (c) => db.cardsByName(given.name).includes(c),
        otherCard: given.card.name,
        card: asked.card.name,
        oneKind: false,
        kinds: kindsOf(asked.name, lists, db).shown,
        answers: [0],
        why: `${named} decks with ${given.card.name} rarely play ${asked.card.name}: ${plays(beside)} do. Without ${given.card.name}, ${plays(without)} play ${asked.card.name}.`,
        spread: spreadOf(beside),
        hides: hiddenBeside(asked.card, undefined, db),
        ownCount: (list) => {
          const own = countsByName(list.cards)
          return own[given.name] ? (own[asked.name] ?? 0) : undefined
        },
      },
    ]
  })
}
