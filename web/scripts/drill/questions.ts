// Writes decklist drilling's questions (docs/decklist-drilling.md) from the lists saved by
// tools/deck-reading/fetch.mjs: a real, well-known list, the cards of it that are shown, and the
// archetypes that are right from those cards. The same lists and seed give the same questions.

import type { CardDb } from '../../src/cards/db.ts'
import type { Card } from '../../src/cards/types.ts'
import {
  cardOf,
  countsByName,
  type SavedList,
  type SavedTournament,
} from '../decklists/standings.ts'
import {
  archetypeOdds,
  type ArchetypeOdds,
  type Candidate,
  candidates,
  isArchetype,
  listKey,
  newestDate,
  rightAnswers,
} from './model.ts'

export interface ShownCard {
  /** A print of the card: look it up with `CardDb.cardOfPrint`. */
  print: string
  name: string
  /** Copies seen, at least 1. */
  count: number
}

/** "Which deck is this?" */
export interface DrillQuestion {
  type: 'archetype'
  /** The archetype of the list the cards are from: one of the right answers. */
  archetype: string
  /** In the order they were drawn. */
  cards: ShownCard[]
  /** The right answers, likeliest first. */
  answers: ArchetypeOdds[]
  why: string
  /** Every archetype at 1% or more, likeliest first: how the question was made. */
  odds: ArchetypeOdds[]
}

/** Different cards shown. */
const FEWEST_CARDS = 3
const MOST_CARDS = 10
const MOST_ANSWERS = 3
/** An archetype is asked about from this many entries, */
const ENOUGH_ENTRIES = 60
/** and from its lists that this many entries played. */
const WELL_KNOWN = 5
/** Archetypes come up as often as they were played this recently. */
const RECENT_DAYS = 14
/** Hands drawn from one archetype before another is picked, so one that is harder to ask about
 *  still comes up about as often as it is played. */
const TRIES = 30

const DAY = 864e5

/** What opponents showed by their first turn, in 28 real games (docs/decklist-drilling.md). */
const MIX: Record<string, number> = {
  Basic: 35,
  Item: 24,
  Energy: 19,
  Supporter: 10,
  'Stage 1': 4,
  Stadium: 4,
  'Stage 2': 3,
  'Pokémon Tool': 2,
}
const mixKind = (card: Card): string =>
  card.kind === 'pokemon' ? card.stage : card.kind === 'trainer' ? card.trainer : 'Energy'

const RARE_CANDY = 'Rare Candy'

/** Numbers from 0 up to 1, the same ones for the same seed (mulberry32). */
function seeded(seed: number): () => number {
  let state = seed | 0
  return () => {
    state = (state + 0x6d2b79f5) | 0
    let t = Math.imul(state ^ (state >>> 15), 1 | state)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** One of `items`, each as likely as its weight. */
function pick<T>(items: T[], weight: (item: T) => number, random: () => number): T {
  let left = random() * items.reduce((sum, item) => sum + weight(item), 0)
  return items.find((item) => (left -= weight(item)) < 0) ?? items[items.length - 1]
}

/** A list's cards that the card data knows, each kind once: its copies, and the name the lists
 *  write (the model's), which for basic Energy isn't the card data's. */
type Deck = Map<Card, { listName: string; copies: number }>

function deckOf(list: SavedList, db: CardDb): Deck {
  const deck: Deck = new Map()
  for (const saved of list.cards) {
    const card = cardOf(saved, db)
    if (!card) continue
    const copies = (deck.get(card)?.copies ?? 0) + saved.count
    deck.set(card, { listName: saved.name, copies })
  }
  return deck
}

/** Whether the cards already shown explain this one being in play: any card but an evolved
 *  Pokémon, or one with what it evolves from, or with its Basic and Rare Candy. */
function canShow(card: Card, shown: Set<string>, db: CardDb): boolean {
  if (card.kind !== 'pokemon' || !card.evolvesFrom) return true
  if (shown.has(card.evolvesFrom)) return true
  return (
    card.stage === 'Stage 2' &&
    shown.has(RARE_CANDY) &&
    db
      .cardsByName(card.evolvesFrom)
      .some((c) => c.kind === 'pokemon' && c.evolvesFrom && shown.has(c.evolvesFrom))
  )
}

/**
 * Draws copies from the deck, a Basic Pokémon first and then in the mix of a real game's first
 * turns, until the question can be asked: from 3 different cards, tried at each new one. A copy
 * of a card already shown adds to its count. Undefined if it still can't be asked at 10.
 */
function draw(
  archetype: string,
  deck: Deck,
  lists: Candidate[],
  db: CardDb,
  random: () => number,
): Pick<DrillQuestion, 'cards' | 'answers' | 'odds'> | undefined {
  const shown = new Map<Card, number>()
  while (shown.size < MOST_CARDS) {
    const names = new Set([...shown.keys()].map((c) => c.name))
    const byKind = new Map<string, [Card, number][]>()
    for (const [card, { copies }] of deck) {
      const kind = mixKind(card)
      const left = copies - (shown.get(card) ?? 0)
      if (left === 0 || (shown.size === 0 && kind !== 'Basic')) continue
      if (canShow(card, names, db)) byKind.set(kind, [...(byKind.get(kind) ?? []), [card, left]])
    }
    if (byKind.size === 0) return undefined
    const [, cards] = pick([...byKind], ([kind]) => MIX[kind], random)
    const [card] = pick(cards, ([, n]) => n, random)
    const isNew = !shown.has(card)
    shown.set(card, (shown.get(card) ?? 0) + 1)
    if (!isNew || shown.size < FEWEST_CARDS) continue

    const seen = [...shown].map(([c, count]) => ({ name: deck.get(c)!.listName, count }))
    const odds = archetypeOdds(lists, seen)
    const answers = rightAnswers(odds)
    if (answers.length > MOST_ANSWERS || !answers.some((a) => a.archetype === archetype)) continue
    return {
      cards: [...shown].map(([c, count]) => ({ print: c.id, name: c.name, count })),
      answers,
      odds: odds.filter((o) => o.odds >= 0.01),
    }
  }
  return undefined
}

const percent = (x: number): string => `${Math.round(100 * x)}%`
const either = (names: string[]): string =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} or ${names.at(-1)}`

interface Entry {
  archetype: string
  list: SavedList
  counts: Record<string, number>
  date: number
}

/** Every right answer with its odds, then the card shown that sets their lists apart the most. */
function whyOf(cards: ShownCard[], deck: Deck, answers: ArchetypeOdds[], entries: Entry[]): string {
  const right = new Set(answers.map((a) => a.archetype))
  const inside = entries.filter((e) => right.has(e.archetype))
  const outside = entries.filter((e) => !right.has(e.archetype))
  const share = (of: Entry[], name: string) =>
    of.length ? of.filter((e) => e.counts[name]).length / of.length : 0
  const odds = `${answers.map((a) => `${a.archetype} ${percent(a.odds)}`).join(', ')}.`
  const shown = new Set(cards.map((c) => c.print))
  const [most] = [...deck]
    .filter(([card]) => shown.has(card.id))
    .map(([{ name }, { listName }]) => ({
      name,
      here: share(inside, listName),
      elsewhere: share(outside, listName),
    }))
    // A hundredth on both sides, so a card hardly anyone plays doesn't win by being rare.
    .sort((a, b) => (b.here + 0.01) / (b.elsewhere + 0.01) - (a.here + 0.01) / (a.elsewhere + 0.01))
  if (!outside.length || most.here <= most.elsewhere) return odds
  return `${odds} ${most.name} says the most: ${percent(most.here)} of ${either([...right])} lists play it, against ${percent(most.elsewhere)} of other decks' lists.`
}

/** The question's identity: its deck and the cards shown, in any order. */
export const questionKey = ({ archetype, cards }: Pick<DrillQuestion, 'archetype' | 'cards'>) =>
  [archetype, ...cards.map((c) => `${c.count} ${c.print}`).sort()].join('|')

/** Up to `count` different questions: fewer when the lists don't have that many to ask. */
export function writeQuestions(
  tournaments: SavedTournament[],
  db: CardDb,
  { seed, count }: { seed: number; count: number },
): DrillQuestion[] {
  const byDate = tournaments.toSorted((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
  const lists = candidates(byDate)
  const recent = newestDate(byDate) - RECENT_DAYS * DAY

  const entries: Entry[] = byDate.flatMap((t) =>
    t.lists.flatMap((list) =>
      isArchetype(list.archetype)
        ? [
            {
              archetype: list.archetype,
              list,
              counts: countsByName(list.cards),
              date: Date.parse(t.date),
            },
          ]
        : [],
    ),
  )
  const plays = new Map<string, number>()
  for (const e of entries) {
    const key = `${e.archetype}|${listKey(e.counts)}`
    plays.set(key, (plays.get(key) ?? 0) + 1)
  }
  const archetypes = [...Map.groupBy(entries, (e) => e.archetype)]
    .map(([name, all]) => ({
      name,
      entries: all.length,
      played: all.filter((e) => e.date >= recent).length,
      known: all.filter((e) => plays.get(`${name}|${listKey(e.counts)}`)! >= WELL_KNOWN),
    }))
    .filter((a) => a.entries >= ENOUGH_ENTRIES && a.known.length > 0 && a.played > 0)
    .sort((a, b) => (a.name < b.name ? -1 : 1))
  if (!archetypes.length) return []

  const random = seeded(seed)
  const questions = new Map<string, DrillQuestion>()
  for (let picks = 0; questions.size < count && picks < count * 3; picks++) {
    const { name, known } = pick(archetypes, (a) => a.played, random)
    for (let tries = 0; tries < TRIES; tries++) {
      // An entry, not a distinct list: a list comes up as often as it was played.
      const { list } = pick(known, () => 1, random)
      const deck = deckOf(list, db)
      const drawn = draw(name, deck, lists, db, random)
      if (!drawn) continue
      const key = questionKey({ archetype: name, cards: drawn.cards })
      if (questions.has(key)) continue
      const why = whyOf(drawn.cards, deck, drawn.answers, entries)
      questions.set(key, { type: 'archetype', archetype: name, ...drawn, why })
      break
    }
  }
  return [...questions.values()]
}
