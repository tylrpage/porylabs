// How many copies of a card, or how much Energy, an archetype's lists play: what a count question
// can ask, its right answers and its why (docs/decklist-drilling.md, "Which answers are right" and
// "Prints and kinds"). Every list played counts, a copied one each time. Copies are of the name.

import type { CardDb } from '../../src/cards/db.ts'
import type { Card } from '../../src/cards/types.ts'
import { cardOf, countsByName, type SavedList } from '../decklists/standings.ts'

/** The right counts hold this share of the lists. */
const HELD = 0.8
const ROUNDING = 1e-9
/** A wider run of right counts teaches nothing, so it isn't asked: for a card, */
export const MOST_CARD_COUNTS = 2
/** and for basic Energy, or all Energy together. */
export const MOST_ENERGY_COUNTS = 3
/** A kind is shown when this share of the lists with its name play it, */
const SHOWN_KIND = 0.1
/** and named in the why when this share of all the archetype's lists add it to the usual kind. */
const TECH_KIND = 0.03

export interface CountShare {
  count: number
  /** 0 to 1, of the archetype's lists. */
  share: number
}

/** The share of the lists that play each count, the lowest count first. */
export function spreadOf(counts: number[]): CountShare[] {
  return [...Map.groupBy(counts, (n) => n)]
    .map(([count, all]) => ({ count, share: all.length / counts.length }))
    .sort((a, b) => a.count - b.count)
}

/**
 * The narrowest run of counts that 80% of the lists play, and the share that do; of two as narrow,
 * the one that more play. Takes each list's count. Undefined when it isn't to be asked: the run is
 * wider than `widest`, or holds both 0 and more.
 */
export function rightCounts(
  counts: number[],
  widest: number,
): { counts: number[]; share: number } | undefined {
  const spread = spreadOf(counts)
  for (let width = 1; width <= widest; width++) {
    let best: { counts: number[]; share: number } | undefined
    // The narrowest run always starts at a count some list plays.
    for (const { count: from } of spread) {
      const run = Array.from({ length: width }, (_, i) => from + i)
      const lists = counts.filter((n) => run.includes(n)).length
      const share = lists / counts.length
      if (share >= HELD - ROUNDING && share > (best?.share ?? 0)) best = { counts: run, share }
    }
    if (best) return best.counts[0] === 0 && width > 1 ? undefined : best
  }
  return undefined
}

/** What a question about all Energy together is about, where others have a card's name. */
export const ALL_ENERGY = 'Energy'

/** Something a count question can ask of an archetype. */
export interface CountTopic {
  type: 'count' | 'energy'
  /** The name counted, or `ALL_ENERGY`. */
  card: string
  /** The name as the lists write it. None for all Energy. */
  listName?: string
  /** A print of each kind the archetype plays, the usual one first. None for all Energy. */
  kinds: string[]
  answers: number[]
  why: string
  spread: CountShare[]
  /** Whether this card's copies are among those counted. */
  counts: (card: Card) => boolean
  /** The list's own count, if it can be asked about this. */
  ownCount: (list: SavedList) => number | undefined
}

export const percent = (x: number): string => `${Math.round(100 * x)}%`

const isEnergy = (name: string, db: CardDb) => db.cardsByName(name)[0]?.kind === 'energy'

/** "3", "15 or 16", "6, 7 or 8". */
export const countsText = (counts: number[]): string =>
  counts.length === 1 ? `${counts[0]}` : `${counts.slice(0, -1).join(', ')} or ${counts.at(-1)}`

/** An Ability or attack only this kind has, which players call it by, or else its print. */
export function kindLabel(kind: Card, others: Card[], db: CardDb): string {
  const texts = (c: Card) =>
    c.kind === 'pokemon' ? [...c.abilities, ...c.attacks].map((t) => t.name) : []
  const theirs = new Set(others.flatMap(texts))
  return texts(kind).find((t) => !theirs.has(t)) ?? db.printLabel(kind.id)
}

/** The kinds of a name to show, the usual one first, and the why's words on those some add to it. */
export function kindsOf(
  name: string,
  lists: SavedList[],
  db: CardDb,
): { shown: string[]; why: string } {
  const having = lists
    .map((list) => {
      const copies = new Map<Card, number>()
      for (const saved of list.cards) {
        const card = saved.name === name ? cardOf(saved, db) : undefined
        if (card) copies.set(card, (copies.get(card) ?? 0) + saved.count)
      }
      return copies
    })
    .filter((copies) => copies.size > 0)
  const kinds = [...new Set(having.flatMap((copies) => [...copies.keys()]))]
    .map((card) => ({ card, lists: having.filter((copies) => copies.has(card)) }))
    .sort((a, b) => b.lists.length - a.lists.length || (a.card.id < b.card.id ? -1 : 1))
  const usual = kinds[0]?.card
  const why = kinds.slice(1).flatMap(({ card, lists: all }) => {
    const adding = all.filter((copies) => copies.has(usual))
    if (adding.length / lists.length < TECH_KIND - ROUNDING) return []
    const spread = spreadOf(adding.map((copies) => copies.get(card)!))
    const most = spread.reduce((a, b) => (b.share > a.share ? b : a))
    const others = kinds.map((k) => k.card).filter((c) => c !== card)
    const label = kindLabel(card, others, db)
    const share = percent(adding.length / lists.length)
    return spread.length === 1
      ? [` ${share} of lists play ${most.count} of them as the ${label} ${card.name}.`]
      : [
          ` ${share} of lists play some of them as the ${label} ${card.name}, usually ${most.count}.`,
        ]
  })
  const shown = kinds.filter((k) => k.lists.length / having.length >= SHOWN_KIND - ROUNDING)
  return { shown: shown.map((k) => k.card.id), why: why.join('') }
}

/** Everything a count question can ask of an archetype, from all its lists. */
export function countTopics(archetype: string, lists: SavedList[], db: CardDb): CountTopic[] {
  const all = lists.map((l) => countsByName(l.cards))
  const names = [...new Set(all.flatMap((counts) => Object.keys(counts)))].sort()
  const topic = (
    copies: number[],
    widest: number,
    rest: Pick<CountTopic, 'type' | 'card' | 'listName' | 'counts' | 'ownCount'>,
    name?: string,
  ): CountTopic[] => {
    const right = rightCounts(copies, widest)
    // Only what the list plays is asked about, so never what most lists don't play.
    if (!right || right.counts[0] === 0) return []
    const kinds = name ? kindsOf(name, lists, db) : { shown: [], why: '' }
    const why = `${percent(right.share)} of ${archetype} decks play ${right.counts.length === 1 ? 'exactly ' : ''}${countsText(right.counts)}.${kinds.why}`
    return [{ ...rest, kinds: kinds.shown, answers: right.counts, why, spread: spreadOf(copies) }]
  }
  const ofNames = names.flatMap((name) => {
    const cards = db.cardsByName(name)
    // Not in the card data, so there is nothing to show.
    if (!cards.length) return []
    const basicEnergy = cards[0].kind === 'energy' && cards[0].basic
    return topic(
      all.map((counts) => counts[name] ?? 0),
      basicEnergy ? MOST_ENERGY_COUNTS : MOST_CARD_COUNTS,
      {
        type: basicEnergy ? 'energy' : 'count',
        card: cards[0].name,
        listName: name,
        counts: (card) => cards.includes(card),
        ownCount: (list) => countsByName(list.cards)[name],
      },
      name,
    ).filter((t) => t.kinds.length > 0)
  })
  const energyIn = (counts: Record<string, number>) =>
    Object.entries(counts).filter(([name]) => isEnergy(name, db))
  const sum = (counts: Record<string, number>) => energyIn(counts).reduce((n, [, c]) => n + c, 0)
  const inAll = topic(all.map(sum), MOST_ENERGY_COUNTS, {
    type: 'energy',
    card: ALL_ENERGY,
    counts: (card) => card.kind === 'energy',
    ownCount: (list) => {
      const counts = countsByName(list.cards)
      // With one Energy card only, this would be the question about that card.
      return energyIn(counts).length > 1 ? sum(counts) : undefined
    },
  })
  return [...ofNames, ...inAll]
}
