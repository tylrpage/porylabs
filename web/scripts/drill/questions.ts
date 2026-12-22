// Writes decklist drilling's questions (docs/decklist-drilling.md) from the lists saved by
// tools/deck-reading/fetch.mjs: a real, well-known list, the cards of it that are shown, and the
// archetypes that are right from those cards, or the counts that are right for its archetype
// (`counts.ts`). The same lists and seed give the same questions.

import { type CardDb, nameKey } from '../../src/cards/db.ts'
import type { Card, PokemonCard } from '../../src/cards/types.ts'
import {
  cardOf,
  countsByName,
  type SavedList,
  type SavedTournament,
} from '../decklists/standings.ts'
import { type CountShare, type CountTopic, countTopics } from './counts.ts'
import {
  archetypeOdds,
  type ArchetypeOdds,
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

/** Set by which cards are shown (docs/decklist-drilling.md, "Difficulty"). */
export const DIFFICULTIES = ['easy', 'medium', 'hard'] as const
export type Difficulty = (typeof DIFFICULTIES)[number]

/** What one build writes as many of each: an archetype question by its difficulty, or a count. */
export const SORTS = [...DIFFICULTIES, 'count', 'energy'] as const
export type Sort = (typeof SORTS)[number]

/** "Which deck is this?" */
export interface ArchetypeQuestion {
  type: 'archetype'
  difficulty: Difficulty
  /** The archetype of the list the cards are from: one of the right answers. */
  archetype: string
  /** In the order they were drawn, an easy question's Energy last. */
  cards: ShownCard[]
  /** The right answers, likeliest first. */
  answers: ArchetypeOdds[]
  /** An easy question's four archetypes by name, `archetype` the only right one. */
  choices?: string[]
  why: string
  /** Every archetype at 1% or more, likeliest first: how the question was made. */
  odds: ArchetypeOdds[]
}

/** "How many copies of this card does this deck play?", of a named archetype. */
export interface CountQuestion {
  /** `energy` asks about one basic Energy, or all Energy together. */
  type: 'count' | 'energy'
  difficulty: 'easy'
  archetype: string
  /** The name counted, all kinds together, or `ALL_ENERGY`. */
  card: string
  /** A print of each kind of it the archetype plays. None for all Energy. */
  kinds: string[]
  /** In the order they were drawn. What is counted is never among them. */
  cards: ShownCard[]
  /** The right counts, a run from the lowest. */
  answers: number[]
  why: string
  /** The share of the archetype's lists that play each count: how the question was made. */
  spread: CountShare[]
}

export type DrillQuestion = ArchetypeQuestion | CountQuestion

export const sortOf = (q: DrillQuestion): Sort => (q.type === 'archetype' ? q.difficulty : q.type)

/** Different cards shown. */
const FEWEST_CARDS = 3
const MOST_CARDS = 10
const MOST_ANSWERS = 3
/** Different cards an easy question shows beyond what it needs. */
const EXTRA_CARDS = 2
const WRONG_CHOICES = 3
/** A Basic many archetypes play is in this share of the archetypes asked about, */
const MANY_ARCHETYPES = 0.25
/** each playing it in this share of its lists. */
const PLAYS_IT = 0.1
/** An archetype is asked about from this many entries, */
const ENOUGH_ENTRIES = 60
/** and from its lists that this many entries played. */
const WELL_KNOWN = 5
/** Archetypes come up as often as they were played this recently. */
const RECENT_DAYS = 14
/** Hands drawn from one list before it can't be asked about, */
const HANDS = 20
/** and lists tried from one archetype before another is picked, so one that is harder to ask
 *  about still comes up about as often as it is played. */
const LISTS = 5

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
export function seeded(seed: number): () => number {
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

/** The word that says which Pokémon it is: "greninja" of Mega Greninja ex, "ogerpon" of Teal Mask
 *  Ogerpon ex, "charizard" of Mega Charizard X ex. */
function species(card: PokemonCard): string {
  const words = nameKey(card.name).split(' ')
  while (words.length > 1 && (words.at(-1) === 'ex' || words.at(-1)!.length === 1)) words.pop()
  return words.at(-1)!
}

/** Whether the archetype's name has the Pokémon in it. */
const isNamed = (card: Card, archetype: string): boolean =>
  card.kind === 'pokemon' && nameKey(archetype).split(' ').includes(species(card))

/** The Pokémon after all it evolves from, its Basic first. Undefined if the deck lacks one. */
function lineOf(card: PokemonCard, deck: Deck): PokemonCard[] | undefined {
  if (!card.evolvesFrom) return [card]
  const from = [...deck.keys()].find((c) => c.kind === 'pokemon' && c.name === card.evolvesFrom)
  const line = from && lineOf(from as PokemonCard, deck)
  return line && [...line, card]
}

/** What a hand is drawn from. */
interface Hand {
  /** Shown from the start. When empty, the first card is a Basic that `first` allows. */
  opening: Card[]
  first: (card: Card) => boolean
  rest: (card: Card) => boolean
  /** Shown once each, after the others. */
  energy: Card[]
  /** Different cards to show beyond what the question needs. */
  extra: number
}

/** The kinds of cards each difficulty shows. Undefined if the deck can't open a hand of it. */
function handOf(
  difficulty: Difficulty,
  archetype: string,
  deck: Deck,
  manyPlay: (listName: string) => boolean,
  random: () => number,
): Hand | undefined {
  const isTrainer = (card: Card) => card.kind === 'trainer'
  const plain = { opening: [], energy: [], extra: 0 }
  if (difficulty === 'hard')
    return { ...plain, first: (c) => manyPlay(deck.get(c)!.listName), rest: isTrainer }
  if (difficulty === 'medium') {
    const unnamed = (c: Card) => c.kind === 'pokemon' && !isNamed(c, archetype)
    return { ...plain, first: unnamed, rest: (c) => unnamed(c) || isTrainer(c) }
  }
  const cards = [...deck.keys()]
  const isPokemon = (c: Card): c is PokemonCard => c.kind === 'pokemon'
  const named = cards.filter(isPokemon).filter((c) => isNamed(c, archetype))
  const lines = named.map((c) => lineOf(c, deck)).filter((line) => line !== undefined)
  if (named.length && !lines.length) return undefined
  return {
    opening: named.length ? pick(lines, (l) => deck.get(l.at(-1)!)!.copies, random) : [],
    first: isPokemon,
    rest: isPokemon,
    energy: cards.filter((c) => c.kind === 'energy' && c.basic),
    extra: EXTRA_CARDS,
  }
}

/**
 * Draws copies from the deck, a Basic Pokémon first and then in the mix of a real game's first
 * turns, until `ask` makes a question of them: from 3 different cards, tried at each new one,
 * and then with the hand's extra cards. A copy of a card already shown adds to its count.
 * Undefined if it still can't be asked at 10 cards, or with every card the hand can show.
 */
function draw<T>(
  hand: Hand,
  deck: Deck,
  db: CardDb,
  random: () => number,
  ask: (shown: [Card, number][]) => T | undefined,
): T | undefined {
  const shown = new Map<Card, number>(hand.opening.map((c) => [c, 1]))
  const size = () => shown.size + hand.energy.length
  const askNow = () =>
    size() >= FEWEST_CARDS && size() <= MOST_CARDS
      ? ask([...shown, ...hand.energy.map((c): [Card, number] => [c, 1])])
      : undefined
  let needed: number | undefined
  let isNew = shown.size > 0
  for (;;) {
    if (isNew) {
      const asked = askNow()
      if (asked) needed ??= size()
      if (asked && size() >= Math.min(needed! + hand.extra, MOST_CARDS)) return asked
      if (size() >= MOST_CARDS) return undefined
    }
    const names = new Set([...shown.keys()].map((c) => c.name))
    const byKind = new Map<string, [Card, number][]>()
    let more = false
    for (const [card, { copies }] of deck) {
      const kind = mixKind(card)
      const left = copies - (shown.get(card) ?? 0)
      const allowed = shown.size ? hand.rest(card) : kind === 'Basic' && hand.first(card)
      if (left === 0 || !allowed || !canShow(card, names, db)) continue
      byKind.set(kind, [...(byKind.get(kind) ?? []), [card, left]])
      more ||= !shown.has(card)
    }
    // Only copies of the cards shown are left: ask with those, if it can be.
    if (!more) return shown.size ? askNow() : undefined
    const [, cards] = pick([...byKind], ([kind]) => MIX[kind], random)
    const [card] = pick(cards, ([, n]) => n, random)
    isNew = !shown.has(card)
    shown.set(card, (shown.get(card) ?? 0) + 1)
  }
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

/** The archetypes by how many cards their average lists share with this one's, the most first. */
function mostAlike(archetype: string, averages: Map<string, Map<string, number>>): string[] {
  const own = averages.get(archetype) ?? new Map<string, number>()
  const shared = (other: Map<string, number>) =>
    [...own].reduce((sum, [name, n]) => sum + Math.min(n, other.get(name) ?? 0), 0)
  return [...averages]
    .filter(([name]) => name !== archetype)
    .map(([name, average]) => ({ name, shared: shared(average) }))
    .sort((a, b) => b.shared - a.shared || (a.name < b.name ? -1 : 1))
    .map((a) => a.name)
}

/** The question's identity: its deck, its difficulty or what it counts, and the cards shown, in
 *  any order. Marks saved before 2026-12-22 have no difficulty. */
export const questionKey = (
  q: Pick<DrillQuestion, 'archetype' | 'cards'> & { difficulty?: Difficulty; card?: string },
) =>
  [
    q.archetype,
    q.card === undefined ? (q.difficulty ?? '') : `count ${q.card}`,
    ...q.cards.map((c) => `${c.count} ${c.print}`).sort(),
  ].join('|')

/** What questions are written from: every list's entry, and the archetypes with enough of them. */
export function questionWriter(tournaments: SavedTournament[], db: CardDb) {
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
  const byArchetype = Map.groupBy(entries, (e) => e.archetype)
  const enough = [...byArchetype]
    .filter(([, all]) => all.length >= ENOUGH_ENTRIES)
    .sort(([a], [b]) => (a < b ? -1 : 1))

  /** Each archetype's average copies of a name, and how many archetypes play each name. */
  const averages = new Map<string, Map<string, number>>()
  const playedIn = new Map<string, number>()
  for (const [name, all] of enough) {
    const copies = new Map<string, number>()
    const having = new Map<string, number>()
    for (const { counts } of all)
      for (const [card, n] of Object.entries(counts)) {
        copies.set(card, (copies.get(card) ?? 0) + n / all.length)
        having.set(card, (having.get(card) ?? 0) + 1)
      }
    averages.set(name, copies)
    for (const [card, n] of having)
      if (n / all.length >= PLAYS_IT) playedIn.set(card, (playedIn.get(card) ?? 0) + 1)
  }
  const manyPlay = (listName: string) =>
    (playedIn.get(listName) ?? 0) >= MANY_ARCHETYPES * enough.length
  const alike = new Map(enough.map(([name]) => [name, mostAlike(name, averages)]))

  const topics = new Map<string, CountTopic[]>()
  const topicsOf = (archetype: string): CountTopic[] => {
    const all = byArchetype.get(archetype) ?? []
    const made =
      topics.get(archetype) ??
      countTopics(
        archetype,
        all.map((e) => e.list),
        db,
      )
    topics.set(archetype, made)
    return made
  }

  /** A question about one of the list's counts, or undefined if it has none to ask. */
  const askCount = (
    list: SavedList,
    type: CountQuestion['type'],
    random: () => number,
  ): CountQuestion | undefined => {
    const { archetype } = list
    if (!isArchetype(archetype)) return undefined
    const askable = topicsOf(archetype).filter((t) => {
      const own = t.ownCount(list)
      return t.type === type && own !== undefined && t.answers.includes(own)
    })
    if (!askable.length) return undefined
    const topic = pick(askable, () => 1, random)
    // Without what is counted: copies of it shown would give the count away, or rule one out.
    const deck: Deck = new Map([...deckOf(list, db)].filter(([card]) => !topic.counts(card)))
    const any = () => true
    const hand: Hand = { opening: [], first: any, rest: any, energy: [], extra: EXTRA_CARDS }
    const { card, kinds, answers, why, spread } = topic
    return draw(hand, deck, db, random, (shown) => ({
      type,
      difficulty: 'easy',
      archetype,
      card,
      kinds,
      cards: shown.map(([c, count]) => ({ print: c.id, name: c.name, count })),
      answers,
      why,
      spread,
    }))
  }

  /** An archetype question of this difficulty from the list, or undefined if it can't make one. */
  const askArchetype = (
    list: SavedList,
    difficulty: Difficulty,
    random: () => number,
  ): ArchetypeQuestion | undefined => {
    const { archetype } = list
    if (!isArchetype(archetype)) return undefined
    const deck = deckOf(list, db)
    const askWith = (shown: [Card, number][]): ArchetypeQuestion | undefined => {
      // Medium is Pokémon and Trainers: not asked from Pokémon alone.
      if (difficulty !== 'easy' && !shown.some(([c]) => c.kind === 'trainer')) return undefined
      const odds = archetypeOdds(
        lists,
        shown.map(([c, count]) => ({ name: deck.get(c)!.listName, count })),
      )
      const answers = rightAnswers(odds)
      const right = new Set(answers.map((a) => a.archetype))
      if (answers.length > MOST_ANSWERS || !right.has(archetype)) return undefined
      const wrong = (alike.get(archetype) ?? []).filter((a) => !right.has(a))
      if (difficulty === 'easy' && wrong.length < WRONG_CHOICES) return undefined
      const cards = shown.map(([c, count]) => ({ print: c.id, name: c.name, count }))
      return {
        type: 'archetype',
        difficulty,
        archetype,
        cards,
        answers,
        ...(difficulty === 'easy' && {
          choices: [archetype, ...wrong.slice(0, WRONG_CHOICES)].sort(),
        }),
        why: '',
        odds: odds.filter((o) => o.odds >= 0.01),
      }
    }
    for (let hands = 0; hands < HANDS; hands++) {
      const hand = handOf(difficulty, archetype, deck, manyPlay, random)
      const question = hand && draw(hand, deck, db, random, askWith)
      if (question)
        return { ...question, why: whyOf(question.cards, deck, question.answers, entries) }
    }
    return undefined
  }

  const archetypes = enough
    .map(([name, all]) => ({
      name,
      /** Entries lately: how often it comes up. */
      played: all.filter((e) => e.date >= recent).length,
      /** Its well-known lists, each as many times as it was played. */
      known: all
        .filter((e) => plays.get(`${name}|${listKey(e.counts)}`)! >= WELL_KNOWN)
        .map((e) => e.list),
    }))
    .filter((a) => a.known.length > 0 && a.played > 0)
  return { archetypes, askArchetype, askCount }
}

/** How many questions one archetype gave, of each sort, and how often it was picked. */
export type Gave = { archetype: string } & Record<Sort, { made: number; tried: number }>

/** Up to `count` different questions of each sort: fewer when the lists don't have that
 *  many to ask. */
export function writeQuestions(
  tournaments: SavedTournament[],
  db: CardDb,
  { seed, count }: { seed: number; count: number },
): { questions: DrillQuestion[]; gave: Gave[] } {
  const { archetypes, askArchetype, askCount } = questionWriter(tournaments, db)
  const none = () => ({ made: 0, tried: 0 })
  const decks = archetypes.map((a) => {
    const gave: Gave = {
      archetype: a.name,
      easy: none(),
      medium: none(),
      hard: none(),
      count: none(),
      energy: none(),
    }
    return { ...a, gave }
  })
  const random = seeded(seed)
  const questions = new Map<string, DrillQuestion>()
  for (const sort of decks.length ? SORTS : []) {
    let made = 0
    for (let picks = 0; made < count && picks < count * 3; picks++) {
      const { known, gave } = pick(decks, (a) => a.played, random)
      gave[sort].tried++
      for (let tries = 0; tries < LISTS; tries++) {
        // An entry, not a distinct list: a list comes up as often as it was played.
        const list = pick(known, () => 1, random)
        const question =
          sort === 'count' || sort === 'energy'
            ? askCount(list, sort, random)
            : askArchetype(list, sort, random)
        if (!question || questions.has(questionKey(question))) continue
        questions.set(questionKey(question), question)
        gave[sort].made++
        made++
        break
      }
    }
  }
  return { questions: [...questions.values()], gave: decks.map((d) => d.gave) }
}
