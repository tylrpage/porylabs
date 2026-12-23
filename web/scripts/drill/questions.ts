// Writes decklist drilling's questions (docs/decklist-drilling.md) from the lists saved by
// tools/deck-reading/fetch.mjs: a real, well-known list, the cards of it that are shown, and the
// archetypes that are right from those cards, or the counts that are right for its archetype
// (`counts.ts`), or for those of its lists that play a card shown (`facts.ts`), or the one card of four
// that its lists play (`techs.ts`). The same lists and seed give the same questions.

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
  type DeckFact,
  type Evidence,
  factArchetype,
  type FactTopic,
  factTopics,
  findFacts,
  playedCards,
} from './facts.ts'
import {
  archetypeOdds,
  type ArchetypeOdds,
  candidates,
  ENOUGH_ENTRIES,
  evenly,
  isArchetype,
  listKey,
  newestDate,
  RECENT_DAYS,
  rightAnswers,
} from './model.ts'
import { popularCards, type TechChoice, type TechTopic, techTopics } from './techs.ts'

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

/** What one build writes as many of each: an archetype question by its difficulty, a count, a
 *  count from a deck fact, or one of the two tech questions. */
export const SORTS = [
  ...DIFFICULTIES,
  'count',
  'energy',
  'fact',
  'goes-with',
  'might-play',
] as const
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
  /** An easy question's two to four archetypes by name, `archetype` the only right one. */
  choices?: string[]
  why: string
  /** Every archetype at 1% or more, likeliest first: how the question was made. */
  odds: ArchetypeOdds[]
}

/** "How many copies of this card does this deck play?", of a named archetype. */
export interface CountQuestion {
  /** `energy` asks about one basic Energy, or all Energy together. `fact` asks where a card shown
   *  changes the usual count, which the page never says before the answer. */
  type: 'count' | 'energy' | 'fact'
  /** Hard for a `fact`, else easy. */
  difficulty: 'easy' | 'hard'
  /** For a `fact`, "Dragapult" for every Dragapult build. */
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
  /** The share of the archetype's lists that play each count: how the question was made. For a
   *  `fact`, of those with its other card. */
  spread: CountShare[]
  /** A `fact`'s card that is shown and changes the count: its name, or a kind's print. */
  otherCard?: string
  /** Set when only the kind in `kinds` is counted, not every kind of the name. */
  oneKind?: true
  /** What the deck fact rests on. A `fact` without it is the rule of one ACE SPEC per deck. */
  evidence?: { older: Evidence; newer: Evidence }
}

/** "This deck shows X. Which of these is it likely to play too?" when it has an `otherCard`, else
 *  "Which of these do some decks of this archetype play?" */
export interface TechQuestion {
  type: 'tech'
  /** Hard when it rests on a deck fact, else medium. */
  difficulty: 'medium' | 'hard'
  /** "Dragapult" for every Dragapult build. */
  archetype: string
  /** The right choice: its name, or a kind's print. */
  card: string
  /** The tech shown that it comes with: its name, or a kind's print. */
  otherCard?: string
  /** In the order they were drawn. No choice is among them. */
  cards: ShownCard[]
  /** Four by name, `answer` the only right one. Shares are of the archetype's lists, or of those with
   *  the `otherCard`. */
  choices: TechChoice[]
  /** The right choice's name among `choices`. */
  answer: string
  why: string
  /** What the deck fact rests on, with an `otherCard`. */
  evidence?: { older: Evidence; newer: Evidence }
}

export type DrillQuestion = ArchetypeQuestion | CountQuestion | TechQuestion

/** Marks saved before 2026-12-22 have no difficulty, so no sort. */
export function sortOf(q: DrillQuestion): Sort
export function sortOf(
  q: DrillQuestion | (Omit<ArchetypeQuestion, 'difficulty'> & { difficulty?: Difficulty }),
): Sort | undefined
export function sortOf(
  q: DrillQuestion | (Omit<ArchetypeQuestion, 'difficulty'> & { difficulty?: Difficulty }),
): Sort | undefined {
  if (q.type === 'archetype') return q.difficulty
  if (q.type === 'tech') return q.otherCard === undefined ? 'might-play' : 'goes-with'
  return q.type
}

/** Different cards shown. */
const FEWEST_CARDS = 3
const MOST_CARDS = 10
const MOST_ANSWERS = 3
/** Different cards an easy question shows beyond what it needs. */
const EXTRA_CARDS = 2
const WRONG_CHOICES = 3
/** Of the counts another card changes, at most this share teach the rule on ACE SPECs. */
export const RULE_SHARE = 0.2
/** A Basic many archetypes play is in this share of the archetypes asked about, */
const MANY_ARCHETYPES = 0.25
/** each playing it in this share of its lists. */
const PLAYS_IT = 0.1
/** An archetype is asked about from its lists that this many entries played. */
const WELL_KNOWN = 5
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
export function pick<T>(items: T[], weight: (item: T) => number, random: () => number): T {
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

/** Whether an archetype is named after a card: its name has the Pokémon in it, or one that evolves from
 *  it, at any distance. */
export function namesakes(db: CardDb): (card: Card, archetype: string) => boolean {
  const evolutions = Map.groupBy(
    db.cards.filter((c) => c.kind === 'pokemon'),
    (c) => c.evolvesFrom,
  )
  const lines = new Map<string, PokemonCard[]>()
  const known = new Map<string, boolean>()
  const lineFrom = (card: PokemonCard): PokemonCard[] => {
    const line = lines.get(card.name) ?? [
      card,
      ...(evolutions.get(card.name) ?? []).flatMap((c) => lineFrom(c)),
    ]
    lines.set(card.name, line)
    return line
  }
  return (card, archetype) => {
    if (card.kind !== 'pokemon') return false
    const key = `${card.name}|${archetype}`
    const is = known.get(key) ?? lineFrom(card).some((c) => isNamed(c, archetype))
    known.set(key, is)
    return is
  }
}

/** The Pokémon after all it evolves from, its Basic first. Undefined if the deck lacks one. */
function lineOf(card: PokemonCard, deck: Deck): PokemonCard[] | undefined {
  if (!card.evolvesFrom) return [card]
  const from = [...deck.keys()].find((c) => c.kind === 'pokemon' && c.name === card.evolvesFrom)
  const line = from && lineOf(from as PokemonCard, deck)
  return line && [...line, card]
}

/** The Basic, Rare Candy and this Stage 2, for a deck that skips the Stage 1. */
function candyLineOf(card: PokemonCard, deck: Deck, db: CardDb): Card[] | undefined {
  const cards = [...deck.keys()]
  const candy = cards.find((c) => c.name === RARE_CANDY)
  if (card.stage !== 'Stage 2' || !candy) return undefined
  const from = new Set(
    db
      .cardsByName(card.evolvesFrom!)
      .flatMap((c) => (c.kind === 'pokemon' && c.evolvesFrom ? [c.evolvesFrom] : [])),
  )
  const basic = cards.find((c) => from.has(c.name))
  return basic && [basic, candy, card]
}

/** What a hand is drawn from. */
interface Hand {
  /** Shown from the start. When empty, the first card is a Basic that `first` allows. */
  opening: Card[]
  first: (card: Card) => boolean
  /** `shown` are the cards already there. */
  rest: (card: Card, shown: Card[]) => boolean
  /** Shown once each, after the others. */
  energy: Card[]
  /** Different cards to show beyond what the question needs. */
  extra: number
}

const any = () => true
/** Any cards, a Basic first, and a couple more than the question needs. */
const ANY_HAND: Hand = { opening: [], first: any, rest: any, energy: [], extra: EXTRA_CARDS }

/** The kinds of cards each difficulty shows. `givesAway` says whether cards shown together leave only
 *  this archetype named after them. */
function handOf(
  difficulty: Difficulty,
  archetype: string,
  deck: Deck,
  manyPlay: (listName: string) => boolean,
  givesAway: (cards: Card[]) => boolean,
  random: () => number,
): Hand {
  const isTrainer = (card: Card) => card.kind === 'trainer'
  const plain = { opening: [], energy: [], extra: 0 }
  if (difficulty === 'hard')
    return { ...plain, first: (c) => manyPlay(deck.get(c)!.listName), rest: isTrainer }
  if (difficulty === 'medium') {
    const unnamed = (c: Card) => c.kind === 'pokemon' && !isNamed(c, archetype)
    return {
      ...plain,
      first: (c) => unnamed(c) && !givesAway([c]),
      rest: (c, shown) => isTrainer(c) || (unnamed(c) && !givesAway([...shown, c])),
    }
  }
  const cards = [...deck.keys()]
  const isPokemon = (c: Card): c is PokemonCard => c.kind === 'pokemon'
  const named = cards.filter(isPokemon).filter((c) => isNamed(c, archetype))
  const lines = named
    .map((c) => lineOf(c, deck))
    .filter((line) => line !== undefined)
    .filter((line) => !givesAway(line))
  return {
    opening: lines.length ? pick(lines, (l) => deck.get(l.at(-1)!)!.copies, random) : [],
    first: (c) => isPokemon(c) && !givesAway([c]),
    // Trainers too: often only they tell apart the decks that share the line.
    rest: (c, shown) => (isPokemon(c) ? !givesAway([...shown, c]) : isTrainer(c)),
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
      const allowed = shown.size
        ? hand.rest(card, [...shown.keys()])
        : kind === 'Basic' && hand.first(card)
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

const shownCard = ([card, count]: [Card, number]): ShownCard => ({
  print: card.id,
  name: card.name,
  count,
})
const percent = (x: number): string => `${Math.round(100 * x)}%`
const either = (names: string[]): string =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} or ${names.at(-1)}`

/** A hand that opens with a card of the deck and what explains it in play, and the cards it is drawn
 *  from: those the `opening` has and those that `shows` allows. A game starts with a Basic, so one is
 *  always shown. Undefined if the deck can't show the card so. */
function handWith(
  isGiven: (card: Card) => boolean,
  shows: (card: Card) => boolean,
  deck: Deck,
  db: CardDb,
  random: () => number,
): { hand: Hand; drawn: Deck } | undefined {
  const copies = ([, { copies }]: [Card, { copies: number }]) => copies
  const [given] = pick(
    [...deck].filter(([c]) => isGiven(c)),
    copies,
    random,
  )
  const basics = [...deck].filter(([c]) => c.kind === 'pokemon' && c.stage === 'Basic' && shows(c))
  const opening: Card[] | undefined =
    given.kind === 'pokemon'
      ? (lineOf(given, deck) ?? candyLineOf(given, deck, db))
      : basics.length
        ? [pick(basics, copies, random)[0], given]
        : undefined
  if (!opening) return undefined
  const drawn: Deck = new Map([...deck].filter(([c]) => opening.includes(c) || shows(c)))
  return { hand: { ...ANY_HAND, opening }, drawn }
}

interface Entry {
  archetype: string
  list: SavedList
  counts: Record<string, number>
  date: number
}

/** Every right answer with its odds, then the card shown that sets their lists apart the most: from the
 *  other choices' lists where there are choices, else from every other deck's. */
function whyOf(
  { cards, answers, choices }: ArchetypeQuestion,
  deck: Deck,
  entries: Entry[],
): string {
  const right = new Set(answers.map((a) => a.archetype))
  const inside = entries.filter((e) => right.has(e.archetype))
  const wrong = choices?.filter((c) => !right.has(c))
  const outside = entries.filter((e) =>
    wrong ? wrong.includes(e.archetype) : !right.has(e.archetype),
  )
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
  return `${odds} ${most.name} says the most: ${percent(most.here)} of ${either([...right])} lists play it, against ${percent(most.elsewhere)} of ${wrong ? either(wrong) : "other decks'"} lists.`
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

/** The question's identity: its deck, its difficulty, what it counts or its choices, and the
 *  cards shown, in any order. Marks saved before 2026-12-22 have no difficulty. */
export const questionKey = (
  q: Pick<DrillQuestion, 'archetype' | 'cards'> & {
    difficulty?: Difficulty
    card?: string
    choices?: (string | TechChoice)[]
  } & Partial<Pick<CountQuestion, 'kinds' | 'otherCard' | 'oneKind'>>,
) =>
  [
    q.archetype,
    q.card === undefined
      ? (q.difficulty ?? '')
      : q.choices
        ? `tech ${q.choices.map((c) => (typeof c === 'string' ? c : c.print)).join()} ${q.card}`
        : `count ${q.card}`,
    ...(q.otherCard === undefined ? [] : [`with ${q.otherCard}`]),
    ...(q.oneKind ? [`kind ${q.kinds?.join()}`] : []),
    ...q.cards.map((c) => `${c.count} ${c.print}`).sort(),
  ].join('|')

/** What an `Askable` is about when it is the rule of one ACE SPEC per deck, and no deck fact. */
export const ACE_SPEC_RULE = 'one ACE SPEC per deck'

/** One thing that can be asked, an archetype's difficulties apart, and the lists to ask it from. */
export interface Askable {
  sort: Sort
  /** "Dragapult" for every Dragapult build, where deck facts and techs count them together. */
  archetype: string
  /** The card counted, or a tech question's right choice: its name, or a kind's print where a deck
   *  fact is about one. Null for an archetype question. */
  card: string | null
  /** The card shown that a deck fact or the rule on ACE SPECs starts from, named the same way. */
  otherCard: string | null
  /** The same for all that one deck fact lets be asked, and for the rule on ACE SPECs. */
  about: unknown
  /** Well-known lists it can be asked from, each as many times as it was played. Can be none. */
  lists: SavedList[]
  /** Undefined when the cards drawn don't make a question: another try may. */
  ask: (list: SavedList, random: () => number) => DrillQuestion | undefined
}

/** What questions are written from: every list's entry, and the archetypes with enough of them. */
export function questionWriter(tournaments: SavedTournament[], db: CardDb) {
  const byDate = tournaments.toSorted((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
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
  const lists = evenly(
    candidates(byDate),
    new Map([...byArchetype].map(([name, all]) => [name, all.length])),
  )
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
  const isNamesake = namesakes(db)
  const shares = new Map<string, number>()
  /** The share of the archetype's lists that play the name. */
  const playShare = (archetype: string, name: string): number => {
    const key = `${archetype}|${name}`
    const all = byArchetype.get(archetype)!
    const share = shares.get(key) ?? all.filter((e) => e.counts[name]).length / all.length
    shares.set(key, share)
    return share
  }
  /** The other archetypes with enough entries named after every card shown that this one is named after, each playing those
   *  cards: Mega Greninja ex is no Greninja deck's. Undefined when it is named after none. */
  const namedAlike = (
    archetype: string,
    cards: { card: Card; listName: string }[],
  ): string[] | undefined => {
    const naming = cards.filter(({ card }) => isNamesake(card, archetype))
    if (!naming.length) return undefined
    return [...alike.keys()].filter(
      (other) =>
        other !== archetype &&
        naming.every((c) => isNamesake(c.card, other) && playShare(other, c.listName) >= PLAYS_IT),
    )
  }
  const alike = new Map(enough.map(([name]) => [name, mostAlike(name, averages)]))

  /** Whether the list's own count of what is asked is a right one. */
  const isRightIn = (t: CountTopic | FactTopic, list: SavedList): boolean => {
    const own = t.ownCount(list)
    return own !== undefined && t.answers.includes(own)
  }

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

  /** A question about this count, from a list whose own is a right one. */
  const askCountOf = (
    archetype: string,
    topic: CountTopic,
    list: SavedList,
    random: () => number,
  ): CountQuestion | undefined => {
    // Without what is counted: copies of it shown would give the count away, or rule one out.
    const deck: Deck = new Map([...deckOf(list, db)].filter(([card]) => !topic.counts(card)))
    const { type, card, kinds, answers, why, spread } = topic
    return draw(ANY_HAND, deck, db, random, (shown) => ({
      type,
      difficulty: 'easy',
      archetype,
      card,
      kinds,
      cards: shown.map(shownCard),
      answers,
      why,
      spread,
    }))
  }

  /** A question about one of the list's counts, or undefined if it has none to ask. */
  const askCount = (
    list: SavedList,
    type: 'count' | 'energy',
    random: () => number,
  ): CountQuestion | undefined => {
    const { archetype } = list
    if (!isArchetype(archetype)) return undefined
    const askable = topicsOf(archetype).filter((t) => t.type === type && isRightIn(t, list))
    if (!askable.length) return undefined
    return askCountOf(
      archetype,
      pick(askable, () => 1, random),
      list,
      random,
    )
  }

  const found = findFacts(byDate, db)
  const ofBuilds = Map.groupBy(entries, (e) => factArchetype(e.archetype))
  const topicsFromFacts = new Map<string, FactTopic[]>()
  const factTopicsOf = (archetype: string): FactTopic[] => {
    const made =
      topicsFromFacts.get(archetype) ??
      factTopics(
        (ofBuilds.get(archetype) ?? []).map((e) => e.list),
        found.facts.filter((f) => f.archetype === archetype),
        db,
      )
    topicsFromFacts.set(archetype, made)
    return made
  }

  /** A question about this count, from a list that plays the card that changes it. */
  const askFactOf = (
    archetype: string,
    topic: FactTopic,
    list: SavedList,
    random: () => number,
  ): CountQuestion | undefined => {
    const made = handWith(topic.isGiven, (c) => !topic.hides(c), deckOf(list, db), db, random)
    if (!made || made.hand.opening.some((c) => c.name === topic.card)) return undefined
    const { card, kinds, answers, why, spread, otherCard, oneKind, link } = topic
    return draw(made.hand, made.drawn, db, random, (shown) => ({
      type: 'fact',
      difficulty: 'hard',
      archetype,
      card,
      kinds,
      cards: shown.map(shownCard),
      answers,
      why,
      spread,
      otherCard,
      ...(oneKind && { oneKind }),
      ...(link && { evidence: { older: link.older, newer: link.newer } }),
    }))
  }

  /** A question about a count that another card of the list changes, with that card shown: by a deck
   *  fact, or by the rule of one ACE SPEC per deck. */
  const askFact = (
    list: SavedList,
    by: 'fact' | 'rule',
    random: () => number,
  ): CountQuestion | undefined => {
    if (!isArchetype(list.archetype)) return undefined
    const archetype = factArchetype(list.archetype)
    const askable = factTopicsOf(archetype).filter(
      (t) => (t.fact ? 'fact' : 'rule') === by && isRightIn(t, list),
    )
    if (!askable.length) return undefined
    // Each fact as likely, however many pairs of its cards can be asked about.
    const facts = [...Map.groupBy(askable, (t) => t.fact).values()]
    const topic = pick(
      pick(facts, () => 1, random),
      () => 1,
      random,
    )
    return askFactOf(archetype, topic, list, random)
  }

  const popular = popularCards(
    [...ofBuilds.values()]
      .filter((all) => all.length >= ENOUGH_ENTRIES)
      .map((all) => all.map((e) => e.list)),
    db,
  )
  const techs = new Map<string, TechTopic[]>()
  const techTopicsOf = (archetype: string): TechTopic[] => {
    const made =
      techs.get(archetype) ??
      techTopics(
        archetype,
        (ofBuilds.get(archetype) ?? []).map((e) => e.list),
        found.facts.filter((f) => f.archetype === archetype),
        popular,
        db,
      )
    techs.set(archetype, made)
    return made
  }

  /** The topic with only the wrong choices this list doesn't play. Undefined if the list can't be
   *  asked about it: it lacks the tech or the right choice, or leaves too few wrong ones. */
  const techIn = (topic: TechTopic, list: SavedList): TechTopic | undefined => {
    const plays = playedCards(list, db)
    if (!plays.has(topic.right.key)) return undefined
    if (topic.given && ![...deckOf(list, db).keys()].some(topic.given.is)) return undefined
    const wrong = topic.wrong.filter((w) => !plays.has(w.key))
    return wrong.length >= WRONG_CHOICES ? { ...topic, wrong } : undefined
  }

  /** A question about this topic, as `techIn` gives it for the list. */
  const askTechOf = (
    archetype: string,
    topic: TechTopic,
    list: SavedList,
    random: () => number,
  ): TechQuestion | undefined => {
    const deck = deckOf(list, db)
    const { given, right, card, why, shows } = topic
    const made = given
      ? handWith(given.is, shows, deck, db, random)
      : { hand: ANY_HAND, drawn: new Map([...deck].filter(([c]) => shows(c))) as Deck }
    if (!made || made.hand.opening.some((c) => c.name === db.cardOfPrint(right.print)!.name))
      return undefined
    // Pokémon beside a Pokémon, so the right one doesn't stand out, and others only if those run out.
    const wrong = topic.wrong
      .map((w) => ({ w, order: random() + (w.kind === right.kind ? 0 : 1) }))
      .sort((a, b) => a.order - b.order)
      .slice(0, WRONG_CHOICES)
      .map(({ w }) => w)
    const choices = [right, ...wrong]
      .map(({ print, name, share }) => ({ print, name, share }))
      .sort((a, b) => (a.name < b.name ? -1 : 1))
    return draw(made.hand, made.drawn, db, random, (shown) => ({
      type: 'tech',
      difficulty: given ? 'hard' : 'medium',
      archetype,
      card,
      ...(given && { otherCard: given.saved }),
      cards: shown.map(shownCard),
      choices,
      answer: right.name,
      why,
      ...(given && { evidence: { older: given.link.older, newer: given.link.newer } }),
    }))
  }

  /** A tech question from a list that plays the right choice, with wrong ones it doesn't play. */
  const askTech = (
    list: SavedList,
    sort: 'goes-with' | 'might-play',
    random: () => number,
  ): TechQuestion | undefined => {
    if (!isArchetype(list.archetype)) return undefined
    const archetype = factArchetype(list.archetype)
    const askable = techTopicsOf(archetype)
      .filter((t) => (t.given ? 'goes-with' : 'might-play') === sort)
      .flatMap((t) => techIn(t, list) ?? [])
    if (!askable.length) return undefined
    // Each fact as likely, however many pairs of its cards can be asked about, and each tech.
    const groups = [...Map.groupBy(askable, (t) => t.fact ?? t).values()]
    const topic = pick(
      pick(groups, () => 1, random),
      () => 1,
      random,
    )
    return askTechOf(archetype, topic, list, random)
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
    const sharing = (cards: Card[]) =>
      namedAlike(
        archetype,
        cards.map((card) => ({ card, listName: deck.get(card)!.listName })),
      )
    const givesAway = (cards: Card[]) => sharing(cards)?.length === 0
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
      const named = sharing(shown.map(([c]) => c))
      const wrong = (alike.get(archetype) ?? []).filter(
        (a) => !right.has(a) && (!named || named.includes(a)),
      )
      if (difficulty === 'easy' && wrong.length < (named ? 1 : WRONG_CHOICES)) return undefined
      const cards = shown.map(shownCard)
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
      const hand = handOf(difficulty, archetype, deck, manyPlay, givesAway, random)
      const question = draw(hand, deck, db, random, askWith)
      if (question) return { ...question, why: whyOf(question, deck, entries) }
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

  /** Everything that can be asked: each archetype at each difficulty, each count, and what deck facts,
   *  the rule on ACE SPECs and techs let be asked of the builds that count together. */
  const askables = (): Askable[] => {
    const ofArchetypes = archetypes.flatMap(({ name: archetype, known }): Askable[] => [
      ...DIFFICULTIES.map((sort) => ({
        sort,
        archetype,
        card: null,
        otherCard: null,
        about: sort,
        lists: known,
        ask: (list: SavedList, random: () => number) => askArchetype(list, sort, random),
      })),
      ...topicsOf(archetype).map((topic) => ({
        sort: topic.type,
        archetype,
        card: topic.card,
        otherCard: null,
        about: topic,
        lists: known.filter((l) => isRightIn(topic, l)),
        ask: (list: SavedList, random: () => number) => askCountOf(archetype, topic, list, random),
      })),
    ])
    const ofGroups = [...Map.groupBy(archetypes, (a) => factArchetype(a.name))].flatMap(
      ([archetype, builds]): Askable[] => {
        const known = builds.flatMap((b) => b.known)
        return [
          ...factTopicsOf(archetype).map((topic) => ({
            sort: 'fact' as const,
            archetype,
            card: topic.oneKind ? topic.kinds[0] : topic.card,
            otherCard: topic.otherCard,
            about: topic.fact ?? ACE_SPEC_RULE,
            lists: known.filter((l) => isRightIn(topic, l)),
            ask: (list: SavedList, random: () => number) =>
              askFactOf(archetype, topic, list, random),
          })),
          ...techTopicsOf(archetype).map((topic) => ({
            sort: topic.given ? ('goes-with' as const) : ('might-play' as const),
            archetype,
            card: topic.card,
            otherCard: topic.given?.saved ?? null,
            about: topic.fact ?? topic,
            lists: known.filter((l) => techIn(topic, l)),
            ask: (list: SavedList, random: () => number) => {
              const own = techIn(topic, list)
              return own && askTechOf(archetype, own, list, random)
            },
          })),
        ]
      },
    )
    return [...ofArchetypes, ...ofGroups]
  }
  return { archetypes, askables, askArchetype, askCount, askFact, askTech, ...found }
}

/** How many questions one archetype gave, of each sort, and how often it was picked. */
export type Gave = { archetype: string } & Record<Sort, { made: number; tried: number }>

/** Up to `count` different questions of each sort: fewer when the lists don't have that
 *  many to ask. With the deck facts found, and how many links the newer lists didn't bear out. */
export function writeQuestions(
  tournaments: SavedTournament[],
  db: CardDb,
  { seed, count }: { seed: number; count: number },
): { questions: DrillQuestion[]; gave: Gave[]; facts: DeckFact[]; failed: number } {
  const { archetypes, askArchetype, askCount, askFact, askTech, facts, failed } = questionWriter(
    tournaments,
    db,
  )
  const none = () => ({ made: 0, tried: 0 })
  const decks = archetypes.map((a) => {
    const gave: Gave = {
      archetype: a.name,
      easy: none(),
      medium: none(),
      hard: none(),
      count: none(),
      energy: none(),
      fact: none(),
      'goes-with': none(),
      'might-play': none(),
    }
    return { ...a, gave }
  })
  const random = seeded(seed)
  const questions = new Map<string, DrillQuestion>()
  for (const sort of decks.length ? SORTS : []) {
    let made = 0
    let rules = 0
    for (let picks = 0; made < count && picks < count * 3; picks++) {
      const { known, gave } = pick(decks, (a) => a.played, random)
      gave[sort].tried++
      for (let tries = 0; tries < LISTS; tries++) {
        // An entry, not a distinct list: a list comes up as often as it was played.
        const list = pick(known, () => 1, random)
        const question =
          sort === 'fact'
            ? ((rules + 1 <= RULE_SHARE * (made + 1) ? askFact(list, 'rule', random) : undefined) ??
              askFact(list, 'fact', random))
            : sort === 'count' || sort === 'energy'
              ? askCount(list, sort, random)
              : sort === 'goes-with' || sort === 'might-play'
                ? askTech(list, sort, random)
                : askArchetype(list, sort, random)
        if (!question || questions.has(questionKey(question))) continue
        questions.set(questionKey(question), question)
        if (question.type === 'fact' && !question.evidence) rules++
        gave[sort].made++
        made++
        break
      }
    }
  }
  return { questions: [...questions.values()], gave: decks.map((d) => d.gave), facts, failed }
}
