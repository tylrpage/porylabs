// Writes decklist drilling's questions (docs/decklist-drilling.md) from the lists saved by
// tools/deck-reading/fetch.mjs: a real, well-known list, the cards of it that are shown, and the
// archetypes that are right from those cards, or the counts that are right for its archetype
// (`counts.ts`), or for those of its lists that play a card shown (`facts.ts`), or the one card of four
// that its lists play (`techs.ts`). The same lists and seed give the same questions.

import { type CardDb, nameKey } from '../../src/cards/db.ts'
import type { Card, PokemonCard } from '../../src/cards/types.ts'
import {
  ARCHETYPE_DIFFICULTIES,
  type ArchetypeDifficulty,
  type Difficulty,
} from '../../src/drill/question.ts'
import {
  type ArchetypeIcons,
  cardOf,
  countsByName,
  type SavedList,
  type SavedTournament,
} from '../decklists/standings.ts'
import { clueText, MOST_CLUES } from './clues.ts'
import {
  type CountShare,
  type CountTopic,
  countTopics,
  isStadium,
  playsOneStadium,
} from './counts.ts'
import { type CountShift, shiftFinder, shiftTopics } from './shifts.ts'
import {
  type DeckFact,
  type Evidence,
  evolvesInto,
  factArchetype,
  type FactTopic,
  factTopics,
  findFacts,
  playedCards,
} from './facts.ts'
import { type Misfits, misfitsOf, PICKABLE_ENTRIES } from './misfits.ts'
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
import { variationTopics } from './variations.ts'
import { popularCards, type TechChoice, type TechTopic, techTopics } from './techs.ts'

export { ARCHETYPE_DIFFICULTIES, type ArchetypeDifficulty, type Difficulty }

export interface ShownCard {
  /** A print of the card: look it up with `CardDb.cardOfPrint`. */
  print: string
  name: string
  /** Copies seen, at least 1. */
  count: number
}

/** What one build writes as many of each: an archetype question by its difficulty, or from a mulligan at
 *  any, a count, a count from a deck fact, or one of the two tech questions. */
export const SORTS = [
  ...ARCHETYPE_DIFFICULTIES,
  'mulligan',
  'count',
  'energy',
  'fact',
  'goes-with',
  'might-play',
] as const
export type Sort = (typeof SORTS)[number]

/** "Which deck is this?" */
export interface ArchetypeQuestion {
  /** `mulligan` asks it from an opponent's mulligan: no Basic Pokémon is shown, and Energy can be. */
  type: 'archetype' | 'mulligan'
  difficulty: ArchetypeDifficulty
  /** The archetype of the list the cards are from: one of the right answers. */
  archetype: string
  /** In the order they were drawn, an easy question's Energy last. */
  cards: ShownCard[]
  /** The right answers, likeliest first. */
  answers: ArchetypeOdds[]
  /** An easy question's four archetypes by name, `archetype` the only right one. */
  choices?: string[]
  why: string
  /** The cards the why names: the clue that settles it. */
  clue: string[]
  /** Why each other deck that can be picked is wrong: the cards shown that don't fit it, against the
   *  likeliest right answer. */
  misfits: Record<string, Misfits>
  /** 0 to 1, for a typed question: see `hardnessOf`. */
  hardness?: number
  /** Every archetype at 1% or more, likeliest first: how the question was made. */
  odds: ArchetypeOdds[]
}

/** "How many copies of this card does this deck play?", of a named archetype. */
export interface CountQuestion {
  /** `energy` asks about one basic Energy, or all Energy together. `fact` asks where a card shown
   *  changes the usual count, which the page never says before the answer. */
  type: 'count' | 'energy' | 'fact'
  difficulty: 'very hard'
  /** For a `fact`, "Dragapult" for every Dragapult build. */
  archetype: string
  /** The name counted, all kinds together, or `ALL_ENERGY`. */
  card: string
  /** A print of each kind of it the archetype plays. None for all Energy. */
  kinds: string[]
  /** In the order they were drawn, a `fact`'s in any order. What is counted is never among them. */
  cards: ShownCard[]
  /** The right counts, a run from the lowest. */
  answers: number[]
  why: string
  /** The share of the archetype's lists that play each count: how the question was made. For a
   *  `fact`, of those with its other card. */
  spread: CountShare[]
  /** A `fact`'s card that is shown and changes the count: its name, or a kind's print. */
  otherCard?: string
  /** What else is worth knowing once answered, which the answer doesn't rest on: a card that shifts the count. */
  funFact?: string
  /** Set when only the kind in `kinds` is counted, not every kind of the name. */
  oneKind?: true
  /** What the question calls the deck where the cards are to say which variant it is: "Lucario". */
  named?: string
  /** What a `fact`'s deck fact rests on. */
  evidence?: { older: Evidence; newer: Evidence }
}

/** "Which of these is this deck likely to play?" when it has an `otherCard`, which only the why names, else
 *  "Which of these do some decks of this archetype play?" */
export interface TechQuestion {
  type: 'tech'
  /** Hard when it rests on a deck fact, else easy. */
  difficulty: 'easy' | 'hard'
  /** "Dragapult" for every Dragapult build. */
  archetype: string
  /** The right choice: its name, or a kind's print. */
  card: string
  /** The tech shown that it comes with: its name, or a kind's print. */
  otherCard?: string
  /** In any order. No choice is among them. */
  cards: ShownCard[]
  /** Four by name, `answer` the only right one. Shares are of the archetype's lists, or of those with
   *  the `otherCard`. */
  choices: TechChoice[]
  /** The right choice's name among `choices`. */
  answer: string
  /** Empty when the shares on the choices say it all. */
  why: string
  /** What the deck fact rests on, with an `otherCard`. */
  evidence?: { older: Evidence; newer: Evidence }
}

export type DrillQuestion =
  | (ArchetypeQuestion & { type: 'archetype' })
  | (ArchetypeQuestion & { type: 'mulligan' })
  | CountQuestion
  | TechQuestion

/** One saved with its mark: before 2026-12-22 without a difficulty, and before 2026-12-24 without misfits. */
export type MarkedArchetypeQuestion = Omit<ArchetypeQuestion, 'difficulty' | 'misfits'> &
  Partial<Pick<ArchetypeQuestion, 'difficulty' | 'misfits'>>

/** One with no difficulty has no sort. */
export function sortOf(q: DrillQuestion): Sort
export function sortOf(q: DrillQuestion | MarkedArchetypeQuestion): Sort | undefined
export function sortOf(q: DrillQuestion | MarkedArchetypeQuestion): Sort | undefined {
  if (q.type === 'archetype') return q.difficulty
  if (q.type === 'mulligan') return q.type
  if (q.type === 'tech') return q.otherCard === undefined ? 'might-play' : 'goes-with'
  return q.type
}

/** Different cards shown. */
const FEWEST_CARDS = 3
const MOST_CARDS = 10
/** A typed question's right answers, when they are variants of one deck. */
const MOST_ANSWERS = 3
/** Different cards an easy question shows beyond what it needs. */
const EXTRA_CARDS = 2
const WRONG_CHOICES = 3
/** A count question shows no card that fewer of the archetype's lists than this play: one looks like a
 *  hint, and is only one list's own choice (owner, 2026-12-22). */
const UNUSUAL = 0.1
/** The right counts must be right in this share of the lists with the cards shown, where at least so many play them. */
const STILL_RIGHT = 2 / 3
const ENOUGH_BESIDE = 15
/** An archetype is asked about from its lists that this many entries played. */
const WELL_KNOWN = 5
/** Hands drawn from one list before it can't be asked about, */
const HANDS = 20
/** and lists tried from one archetype before another is picked, so one that is harder to ask
 *  about still comes up about as often as it is played. */
const LISTS = 5
/** Archetypes picked for each question wanted, before a sort is left short. Which deck it is takes much
 *  longer to try than the others. */
const PICKS = { deck: 3, other: 20 }

/** A medium question is at most this hard, */
const MEDIUM_MOST = 0.5
/** and a hard one at least this. Those between are neither, so the two feel different. */
const HARD_LEAST = 0.6

const DAY = 864e5

/**
 * How hard a "Which deck is this?" is to type the answer to, 0 to 1 (owner, 2026-12-22). Counted twice: how
 * few cards are shown beyond the clue that settles it. Once each: how many cards that clue takes together,
 * how little the card that says the most says alone, and how niche the deck is.
 */
export function hardnessOf(shown: number, clue: number, alone: number, niche: number): number {
  const few = 1 - (shown - clue) / (MOST_CARDS - 1)
  return (2 * few + (clue - 1) / (MOST_CLUES - 1) + (1 - alone) + niche) / 5
}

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

/** Whether a card gives an archetype away: the archetype's name or its icons have the Pokémon in them, or
 *  one that evolves from it, at any distance. */
export function giveaways(
  db: CardDb,
  icons: ArchetypeIcons,
): (card: Card, archetype: string) => boolean {
  const evolutions = Map.groupBy(
    db.cards.filter((c) => c.kind === 'pokemon'),
    (c) => c.evolvesFrom,
  )
  const speciesFrom = (card: PokemonCard): string[] => [
    species(card),
    ...(evolutions.get(card.name) ?? []).flatMap(speciesFrom),
  ]
  const known = new Map<string, boolean>()
  return (card, archetype) => {
    if (card.kind !== 'pokemon') return false
    const key = `${card.name}|${archetype}`
    const before = known.get(key)
    if (before !== undefined) return before
    // An icon's name is "lucario-mega", or "ho-oh".
    const pictured = (icons[archetype] ?? []).flatMap((icon) => [icon, ...icon.split('-')])
    const words = new Set([...nameKey(archetype).split(' '), ...pictured])
    const is = speciesFrom(card).some((name) => words.has(name))
    known.set(key, is)
    return is
  }
}

/** Whether two archetypes are variants of one deck: their names start with the same Pokémon, whatever form
 *  or owner they give it, or one has the other's whole name in it. Dragapult and Dragapult Dudunsparce,
 *  Mega Lucario and Lucario Hariyama, but not Alakazam Dudunsparce and Lopunny Dudunsparce. */
export function areVariants(a: string, b: string): boolean {
  const main = (name: string) =>
    name.split(' ').find((word) => word !== 'Mega' && !word.endsWith("'s"))
  return main(a) === main(b) || ` ${a} `.includes(` ${b} `) || ` ${b} `.includes(` ${a} `)
}

/** Whether the card and the archetype name the same owner: N's PP Up and N's Zoroark, Team Rocket's
 *  Articuno and Rocket's Honchkrow. */
function sharesOwner(card: Card, archetype: string): boolean {
  const words = nameKey(archetype).split(' ')
  return nameKey(card.name)
    .split(' ')
    .some((word) => word.endsWith("'s") && words.includes(word))
}

/** Whether both are ACE SPECs: a deck plays one at most, so seeing one says the other isn't there (owner,
 *  2026-12-24). `asked` is a name or a kind's print. */
const givesAceSpecAway = (asked: string, shown: Card, db: CardDb): boolean =>
  !!shown.aceSpec && !!(db.cardOfPrint(asked) ?? db.cardsByName(asked)[0])?.aceSpec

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
  /** Shown from the start. When empty, the first card is a Basic, but for a mulligan. */
  opening: Card[]
  /** What it can show. */
  shows: (card: Card) => boolean
  /** No Basic is shown, and an evolved Pokémon can be without what it evolves from: nothing is in play. */
  isMulligan: boolean
  /** Shown once each, after the others. */
  energy: Card[]
  /** Different cards to show beyond what the question needs. */
  extra: number
}

/** Any cards, a Basic first, and a couple more than the question needs. */
const ANY_HAND: Hand = {
  opening: [],
  shows: () => true,
  isMulligan: false,
  energy: [],
  extra: EXTRA_CARDS,
}

/** The kinds of cards each difficulty shows. */
function handOf(
  difficulty: ArchetypeDifficulty,
  isMulligan: boolean,
  deck: Deck,
  givesAway: (card: Card) => boolean,
  hasItsOwner: (card: Card) => boolean,
): Hand {
  const isEasy = difficulty === 'easy'
  const shows = (c: Card) => {
    // An owner's name is a hint for easy questions only.
    if (!isEasy && hasItsOwner(c)) return false
    if (c.kind === 'pokemon') return !givesAway(c) && !(isMulligan && c.stage === 'Basic')
    // An easy question has its Energy apart, below.
    return c.kind === 'trainer' || (isMulligan && !isEasy)
  }
  const energy = isEasy ? [...deck.keys()].filter((c) => c.kind === 'energy' && c.basic) : []
  return { opening: [], shows, isMulligan, energy, extra: isEasy ? EXTRA_CARDS : 0 }
}

/**
 * Draws cards from the deck, a Basic Pokémon first (but for a mulligan) and then in the mix of a real game's
 * first turns, until `ask` makes a question of them: from 3 cards, tried at each new one, and then with the
 * hand's extra cards. A card played in more copies comes up sooner, but only once: no question turns on how
 * many are shown, so a second copy would say nothing (owner, 2026-12-24).
 * Undefined if it still can't be asked at 10 cards, or with every card the hand can show.
 */
function draw<T>(
  hand: Hand,
  deck: Deck,
  db: CardDb,
  random: () => number,
  ask: (shown: [Card, number][]) => T | undefined,
): T | undefined {
  const shown = new Set(hand.opening)
  const size = () => shown.size + hand.energy.length
  const askNow = () =>
    size() >= FEWEST_CARDS && size() <= MOST_CARDS
      ? ask([...shown, ...hand.energy].map((c) => [c, 1]))
      : undefined
  let needed: number | undefined
  for (;;) {
    if (shown.size) {
      const asked = askNow()
      if (asked) needed ??= size()
      if (asked && size() >= Math.min(needed! + hand.extra, MOST_CARDS)) return asked
      if (size() >= MOST_CARDS) return undefined
    }
    const names = new Set([...shown].map((c) => c.name))
    const byKind = new Map<string, [Card, number][]>()
    for (const [card, { copies }] of deck) {
      const kind = mixKind(card)
      const inTurn = hand.isMulligan || (shown.size ? canShow(card, names, db) : kind === 'Basic')
      if (shown.has(card) || !inTurn || !hand.shows(card)) continue
      byKind.set(kind, [...(byKind.get(kind) ?? []), [card, copies]])
    }
    // Every card is shown: ask with those, if it can be.
    if (!byKind.size) return shown.size ? askNow() : undefined
    const [, cards] = pick([...byKind], ([kind]) => MIX[kind], random)
    const [card] = pick(cards, ([, n]) => n, random)
    shown.add(card)
  }
}

/** The cards shown in any order, where the first drawn is the one to find: its place would point it out. */
const inAnyOrder = <T>(shown: T[], random: () => number): T[] =>
  shown
    .map((card) => ({ card, order: random() }))
    .sort((a, b) => a.order - b.order)
    .map(({ card }) => card)

const shownCard = ([card, count]: [Card, number]): ShownCard => ({
  print: card.id,
  name: card.name,
  count,
})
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

/** One thing that can be asked, an archetype's difficulties apart, and the lists to ask it from. */
export interface Askable {
  sort: Sort
  difficulty: Difficulty
  /** "Dragapult" for every Dragapult build, where deck facts and techs count them together. */
  archetype: string
  /** The card counted, or a tech question's right choice: its name, or a kind's print where a deck
   *  fact is about one. Null for an archetype question. */
  card: string | null
  /** The card shown that a deck fact starts from, named the same way. */
  otherCard: string | null
  /** Set when the right answer is that the deck doesn't play the card. */
  isAbsent?: true
  /** The same for all that one deck fact lets be asked. */
  about: unknown
  /** Well-known lists it can be asked from, each as many times as it was played. Can be none. */
  lists: SavedList[]
  /** Undefined when the cards drawn don't make a question: another try may. */
  ask: (list: SavedList, random: () => number) => DrillQuestion | undefined
}

/** What questions are written from: every list's entry, and the archetypes with enough of them. */
export function questionWriter(
  tournaments: SavedTournament[],
  db: CardDb,
  icons: ArchetypeIcons = {},
) {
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

  /** Every archetype that can be picked, by name. */
  const decks = [...byArchetype]
    .filter(([, all]) => all.length >= PICKABLE_ENTRIES)
    .map(([name]) => name)
    .sort()

  /** Each archetype's average copies of a name. */
  const averages = new Map<string, Map<string, number>>()
  for (const [name, all] of enough) {
    const copies = new Map<string, number>()
    for (const { counts } of all)
      for (const [card, n] of Object.entries(counts))
        copies.set(card, (copies.get(card) ?? 0) + n / all.length)
    averages.set(name, copies)
  }
  const isGiveaway = giveaways(db, icons)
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

  /** The share of the archetype's lists that play each name. */
  const shares = new Map<string, Map<string, number>>()
  const sharesIn = (archetype: string): Map<string, number> => {
    const known = shares.get(archetype)
    if (known) return known
    const all = byArchetype.get(archetype) ?? []
    const playing = new Map<string, number>()
    for (const { counts } of all)
      for (const name of Object.keys(counts)) playing.set(name, (playing.get(name) ?? 0) + 1)
    const made = new Map([...playing].map(([name, n]) => [name, n / all.length]))
    shares.set(archetype, made)
    return made
  }

  const inTime = (all: Entry[]) => all.map((e) => ({ list: e.list, newer: e.date >= recent }))
  const finders = new Map<string, ReturnType<typeof shiftFinder>>()
  const finderOf = (archetype: string) => {
    const made = finders.get(archetype) ?? shiftFinder(inTime(byArchetype.get(archetype)!), db)
    finders.set(archetype, made)
    return made
  }
  const shifts = new Map<CountTopic, CountShift[]>()
  /** The cards that shift this count, the one that shifts it most first. */
  const shiftsOf = (archetype: string, topic: CountTopic): CountShift[] => {
    const { listName } = topic
    const all = shifts.get(topic) ?? (listName === undefined ? [] : finderOf(archetype)(listName))
    shifts.set(topic, all)
    return all
  }
  const namesOf = new Map<SavedList, Set<string>>()
  /** Whether the right counts are still right in the lists that play these cards, by the names the lists write.
   *  Too few lists can't say they aren't. */
  const holdsBeside = (
    shown: string[],
    lists: SavedList[],
    { answers, copies }: { answers: number[]; copies: (list: SavedList) => number | undefined },
  ): boolean => {
    const counts = lists.flatMap((list) => {
      const names = namesOf.get(list) ?? new Set(list.cards.map((c) => c.name))
      namesOf.set(list, names)
      return shown.every((name) => names.has(name)) ? (copies(list) ?? []) : []
    })
    const right = counts.filter((n) => answers.includes(n)).length
    return counts.length < ENOUGH_BESIDE || right >= STILL_RIGHT * counts.length
  }

  /** A question about this count, from a list whose own is a right one. */
  const askCountOf = (
    archetype: string,
    topic: CountTopic,
    list: SavedList,
    random: () => number,
  ): CountQuestion | undefined => {
    // Without what is counted: copies of it shown would give the count away, or rule one out.
    const usual = sharesIn(archetype)
    const lists = byArchetype.get(archetype)!.map((e) => e.list)
    // Nor with a card that shifts the count, or that comes to one: the counts of all the lists would be the wrong
    // ones beside it (owner, 2026-12-24). A deck fact's question is for those.
    const shifting = shiftsOf(archetype, topic)
    const shiftsIt = (c: Card, listName: string) =>
      shifting.some((s) => s.card.name === c.name || evolvesInto(s.card, c.name, db)) ||
      !holdsBeside([listName], lists, topic)
    const deck: Deck = new Map(
      [...deckOf(list, db)].filter(
        ([card, { listName }]) =>
          !topic.counts(card) &&
          !givesAceSpecAway(topic.card, card, db) &&
          (usual.get(listName) ?? 0) >= UNUSUAL &&
          !shiftsIt(card, listName),
      ),
    )
    const { type, card, kinds, answers, why, spread } = topic
    return draw(ANY_HAND, deck, db, random, (shown) => {
      const names = shown.map(([c]) => deck.get(c)!.listName)
      if (!holdsBeside(names, lists, topic)) return undefined
      return {
        type,
        difficulty: 'very hard',
        archetype,
        card,
        kinds,
        cards: shown.map(shownCard),
        answers,
        why,
        ...(shifting.length && { funFact: shifting[0].why }),
        spread,
      }
    })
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
  /** What a list's variation rules out, of a deck's own lists, */
  const variationsOf = (archetype: string): FactTopic[] =>
    variationTopics(archetype, inTime(ofBuilds.get(archetype) ?? []), db)
  /** and of its lists beside those of each named variant, called what both are: "Lucario". */
  const variantTopicsOf = (archetype: string): (FactTopic & { named: string })[] => {
    const own = byArchetype.get(archetype) ?? []
    const known = new Set(factTopicsOf(archetype).map((t) => `${t.otherCard}|${t.card}`))
    return enough.flatMap(([other, all]) => {
      if (factArchetype(other) === factArchetype(archetype) || !areVariants(other, archetype))
        return []
      const words = other.split(' ')
      const named = archetype
        .split(' ')
        .filter((word) => words.includes(word))
        .join(' ')
      return variationTopics(named, inTime([...own, ...all]), db).flatMap((t) => {
        const key = `${t.otherCard}|${t.card}`
        if (known.has(key)) return []
        known.add(key)
        return [{ ...t, named }]
      })
    })
  }
  const topicsFromFacts = new Map<string, FactTopic[]>()
  const factTopicsOf = (archetype: string): FactTopic[] => {
    const known = topicsFromFacts.get(archetype)
    if (known) return known
    const ofFacts = factTopics(
      (ofBuilds.get(archetype) ?? []).map((e) => e.list),
      found.facts.filter((f) => f.archetype === archetype),
      db,
    )
    // How many, where a fact doesn't already say whether.
    const ofShifts = shiftTopics(archetype, inTime(ofBuilds.get(archetype) ?? []), db).filter(
      (s) => !ofFacts.some((f) => f.card === s.card && f.otherCard === s.otherCard),
    )
    const oneStadium = playsOneStadium(
      (ofBuilds.get(archetype) ?? []).map((e) => e.list),
      db,
    )
    const ofVariations = variationsOf(archetype).filter(
      (v) =>
        ![...ofFacts, ...ofShifts].some((t) => t.card === v.card && t.otherCard === v.otherCard),
    )
    // Whether a Stadium is played can be asked by its name, but how many only where there is one kind.
    const made = [...ofFacts, ...ofShifts, ...ofVariations].filter(
      (t) => t.answers[0] === 0 || oneStadium || !db.cardsByName(t.card).some(isStadium),
    )
    topicsFromFacts.set(archetype, made)
    return made
  }

  /** A question about this count, from a list that plays the card that changes it. */
  const askFactOf = (
    archetype: string,
    topic: FactTopic & { named?: string },
    list: SavedList,
    random: () => number,
  ): CountQuestion | undefined => {
    const shows = (c: Card) => !topic.hides(c) && !givesAceSpecAway(topic.card, c, db)
    const made = handWith(topic.isGiven, shows, deckOf(list, db), db, random)
    if (!made || made.hand.opening.some((c) => c.name === topic.card)) return undefined
    const { card, kinds, answers, why, spread, otherCard, oneKind, link, named } = topic
    const own = list.archetype!
    const all = topic.named
      ? enough.filter(([name]) => areVariants(name, own)).flatMap(([, of]) => of)
      : (ofBuilds.get(archetype) ?? [])
    const lists = all.map((e) => e.list)
    const beside = { answers, copies: topic.ownCount }
    return draw(made.hand, made.drawn, db, random, (shown) => {
      const names = shown.map(([c]) => made.drawn.get(c)!.listName)
      if (!holdsBeside(names, lists, beside)) return undefined
      return {
        type: 'fact',
        difficulty: 'very hard',
        archetype,
        card,
        kinds,
        cards: inAnyOrder(shown, random).map(shownCard),
        answers,
        why,
        spread,
        otherCard,
        ...(oneKind && { oneKind }),
        ...(named && { named }),
        ...(link && { evidence: { older: link.older, newer: link.newer } }),
      }
    })
  }

  /** A question about a count that another card of the list changes, with that card shown: by a
   *  deck fact. */
  const askFact = (list: SavedList, random: () => number): CountQuestion | undefined => {
    if (!isArchetype(list.archetype)) return undefined
    const archetype = factArchetype(list.archetype)
    const askable = factTopicsOf(archetype).filter((t) => isRightIn(t, list))
    if (!askable.length) return undefined
    // Each fact as likely, however many pairs of its cards can be asked about.
    const facts = [...Map.groupBy(askable, (t) => t.fact ?? t.card).values()]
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
        (ofBuilds.get(archetype) ?? []).map((e) => e.list),
        found.facts.filter((f) => f.archetype === archetype),
        popular,
        db,
        (card) => isGiveaway(card, archetype),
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
    const { given, right, card, why } = topic
    const isAceSpec = ({ print }: { print: string }) => !!db.cardOfPrint(print)!.aceSpec
    const shows = (c: Card) => topic.shows(c) && !givesAceSpecAway(right.print, c, db)
    const made = given
      ? handWith(given.is, shows, deck, db, random)
      : { hand: ANY_HAND, drawn: new Map([...deck].filter(([c]) => shows(c))) as Deck }
    if (!made || made.hand.opening.some((c) => c.name === db.cardOfPrint(right.print)!.name))
      return undefined
    // Never one ACE SPEC beside another, shown or offered: only one of them can be played.
    const hasAceSpec = isAceSpec(right) || [...made.drawn.keys()].some((c) => c.aceSpec)
    // Pokémon beside a Pokémon, so the right one doesn't stand out, and others only if those run out.
    const wrong = topic.wrong
      .filter((w) => !hasAceSpec || !isAceSpec(w))
      .map((w) => ({ w, order: random() + (w.kind === right.kind ? 0 : 1) }))
      .sort((a, b) => a.order - b.order)
      .slice(0, WRONG_CHOICES)
      .map(({ w }) => w)
    if (wrong.length < WRONG_CHOICES) return undefined
    const choices = [right, ...wrong]
      .map(({ print, name, share }) => ({ print, name, share }))
      .sort((a, b) => (a.name < b.name ? -1 : 1))
    return draw(made.hand, made.drawn, db, random, (shown) => ({
      type: 'tech',
      difficulty: given ? 'hard' : 'easy',
      archetype,
      card,
      ...(given && { otherCard: given.saved }),
      cards: inAnyOrder(shown, random).map(shownCard),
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

  /** An archetype question of this difficulty from the list, or from a mulligan of it. Undefined if it can't
   *  make one. */
  const askArchetype = (
    list: SavedList,
    difficulty: ArchetypeDifficulty,
    random: () => number,
    type: ArchetypeQuestion['type'] = 'archetype',
  ): ArchetypeQuestion | undefined => {
    const isMulligan = type === 'mulligan'
    const { archetype } = list
    if (!isArchetype(archetype)) return undefined
    const deck = deckOf(list, db)
    const askWith = (shown: [Card, number][]): ArchetypeQuestion | undefined => {
      const odds = archetypeOdds(
        lists,
        shown.map(([c, count]) => ({ name: deck.get(c)!.listName, count })),
      )
      const answers = rightAnswers(odds)
      const right = new Set(answers.map((a) => a.archetype))
      if (!right.has(archetype)) return undefined
      // Each right answer can be picked: else another card is shown.
      if (!answers.every((a) => decks.includes(a.archetype))) return undefined
      // One deck to learn, or variants of it when typing (owner, 2026-12-22): else another card is shown.
      const most = difficulty === 'easy' ? 1 : MOST_ANSWERS
      if (answers.length > most || !answers.every((a) => areVariants(a.archetype, archetype)))
        return undefined
      // No card gives any right answer away, not only the deck the cards are from.
      const hints = ([card]: [Card, number]) =>
        answers.some(
          (a) =>
            (difficulty !== 'easy' && sharesOwner(card, a.archetype)) ||
            isGiveaway(card, a.archetype),
        )
      if (shown.some(hints)) return undefined
      const wrong = (alike.get(archetype) ?? []).filter((a) => !right.has(a))
      if (difficulty === 'easy' && wrong.length < WRONG_CHOICES) return undefined
      const choices =
        difficulty === 'easy' ? [archetype, ...wrong.slice(0, WRONG_CHOICES)].sort() : undefined
      // Asked only when a few of the cards rule out the rest, so the why can say which.
      const settled = clueText(
        shown.map(([card]) => ({
          name: card.name,
          listName: deck.get(card)!.listName,
          isEnergy: isMulligan && card.kind === 'energy',
        })),
        answers.map((a) => a.archetype),
        choices,
        byArchetype,
      )
      if (!settled) return undefined
      const { why, clue, size, alone } = settled
      // As many cards beyond the clue as are shown, however many its Energy is.
      const beyond = shown.length - clue.length
      const hardness = hardnessOf(beyond + size, size, alone, nicheOf(archetype))
      if (difficulty === 'medium' && hardness > MEDIUM_MOST) return undefined
      if (difficulty === 'hard' && hardness < HARD_LEAST) return undefined
      // Every wrong pick can be told why.
      const picks = (choices ?? decks).filter((a) => !right.has(a))
      const misfits = misfitsOf(
        shown.map(([card]) => deck.get(card)!.listName),
        answers[0].archetype,
        picks,
        byArchetype,
      )
      if (!picks.every((a) => misfits[a])) return undefined
      return {
        type,
        difficulty,
        archetype,
        cards: shown.map(shownCard),
        answers,
        ...(choices && { choices }),
        why,
        clue,
        misfits,
        ...(difficulty !== 'easy' && { hardness }),
        odds: odds.filter((o) => o.odds >= 0.01),
      }
    }
    const hand = handOf(
      difficulty,
      isMulligan,
      deck,
      (card) => isGiveaway(card, archetype),
      (card) => sharesOwner(card, archetype),
    )
    for (let hands = 0; hands < HANDS; hands++) {
      const question = draw(hand, deck, db, random, askWith)
      if (question) return question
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

  /** 0 to 1: the share of the other archetypes that come up more. */
  const nicheOf = (archetype: string): number => {
    const played = archetypes.find((a) => a.name === archetype)?.played ?? 0
    return archetypes.filter((a) => a.played > played).length / Math.max(archetypes.length - 1, 1)
  }

  /** Everything that can be asked: each archetype at each difficulty, each count, and what deck
   *  facts and techs let be asked of the builds that count together. */
  const askables = (): Askable[] => {
    const ofArchetypes = archetypes.flatMap(({ name: archetype, known }): Askable[] => [
      ...ARCHETYPE_DIFFICULTIES.map((sort) => ({
        sort,
        difficulty: sort,
        archetype,
        card: null,
        otherCard: null,
        about: sort,
        lists: known,
        ask: (list: SavedList, random: () => number) => askArchetype(list, sort, random),
      })),
      ...ARCHETYPE_DIFFICULTIES.map((difficulty) => ({
        sort: 'mulligan' as const,
        difficulty,
        archetype,
        card: null,
        otherCard: null,
        about: `mulligan ${difficulty}`,
        lists: known,
        ask: (list: SavedList, random: () => number) =>
          askArchetype(list, difficulty, random, 'mulligan'),
      })),
      ...topicsOf(archetype).map((topic) => ({
        sort: topic.type,
        difficulty: 'very hard' as const,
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
            difficulty: 'very hard' as const,
            archetype,
            card: topic.oneKind ? topic.kinds[0] : topic.card,
            otherCard: topic.otherCard,
            ...(topic.answers[0] === 0 && { isAbsent: true as const }),
            about: topic.fact ?? `${archetype} ${topic.card}`,
            lists: known.filter((l) => isRightIn(topic, l)),
            ask: (list: SavedList, random: () => number) =>
              askFactOf(archetype, topic, list, random),
          })),
          ...techTopicsOf(archetype).map((topic) => ({
            sort: topic.given ? ('goes-with' as const) : ('might-play' as const),
            difficulty: topic.given ? ('hard' as const) : ('easy' as const),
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
    const ofVariants = archetypes.flatMap(({ name: archetype, known }) =>
      variantTopicsOf(archetype).map((topic): Askable => ({
        sort: 'fact',
        difficulty: 'very hard',
        archetype,
        card: topic.card,
        otherCard: topic.otherCard,
        isAbsent: true,
        about: `${topic.named} ${topic.card}`,
        lists: known.filter((l) => isRightIn(topic, l)),
        ask: (list, random) => askFactOf(archetype, topic, list, random),
      })),
    )
    return [...ofArchetypes, ...ofGroups, ...ofVariants]
  }
  return { archetypes, decks, askables, askArchetype, askCount, askFact, askTech, ...found }
}

/** How many questions one archetype gave, of each sort, and how often it was picked. */
export type Gave = { archetype: string } & Record<Sort, { made: number; tried: number }>

/** Up to `count` different questions of each sort: fewer when the lists don't have that
 *  many to ask. With the deck facts found, and how many links the newer lists didn't bear out. */
export function writeQuestions(
  tournaments: SavedTournament[],
  db: CardDb,
  {
    seed,
    count,
    icons,
    repeats = false,
    sorts = SORTS,
  }: {
    seed: number
    count: number
    icons?: ArchetypeIcons
    repeats?: boolean
    sorts?: readonly Sort[]
  },
): { questions: DrillQuestion[]; gave: Gave[]; facts: DeckFact[]; failed: number } {
  const { archetypes, askArchetype, askCount, askFact, askTech, facts, failed } = questionWriter(
    tournaments,
    db,
    icons,
  )
  const none = () => ({ made: 0, tried: 0 })
  const decks = archetypes.map((a) => {
    const gave: Gave = {
      archetype: a.name,
      easy: none(),
      medium: none(),
      hard: none(),
      mulligan: none(),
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
  const settled = new Set<string>()
  /** What a question teaches: an archetype question's clue, the deck fact, or the card asked about. */
  const lessonOf = (q: DrillQuestion): string => {
    if (q.type === 'archetype' || q.type === 'mulligan') return q.clue.toSorted().join()
    const { evidence } = q
    const fact = facts.findIndex((f) => f.links.some((l) => l.older === evidence?.older))
    return fact < 0 ? `${q.archetype} ${q.card}` : `fact ${fact}`
  }
  for (const sort of decks.length ? sorts : []) {
    let made = 0
    for (
      let picks = 0;
      made < count &&
      picks <
        count *
          PICKS[
            sort === 'easy' || sort === 'medium' || sort === 'hard' || sort === 'mulligan'
              ? 'deck'
              : 'other'
          ];
      picks++
    ) {
      const { known, gave } = pick(decks, (a) => a.played, random)
      gave[sort].tried++
      // Each difficulty of a mulligan question in turn, so its section has all three.
      const difficulty = ARCHETYPE_DIFFICULTIES[picks % ARCHETYPE_DIFFICULTIES.length]
      for (let tries = 0; tries < LISTS; tries++) {
        // An entry, not a distinct list: a list comes up as often as it was played.
        const list = pick(known, () => 1, random)
        const question =
          sort === 'fact'
            ? askFact(list, random)
            : sort === 'count' || sort === 'energy'
              ? askCount(list, sort, random)
              : sort === 'goes-with' || sort === 'might-play'
                ? askTech(list, sort, random)
                : sort === 'mulligan'
                  ? askArchetype(list, difficulty, random, sort)
                  : askArchetype(list, sort, random)
        if (!question || questions.has(questionKey(question))) continue
        // Each lesson once in a sort (owner, 2026-12-22).
        const lesson = `${sort} ${lessonOf(question)}`
        if (settled.has(lesson) && !repeats) continue
        settled.add(lesson)
        questions.set(questionKey(question), question)
        gave[sort].made++
        made++
        break
      }
    }
  }
  return { questions: [...questions.values()], gave: decks.map((d) => d.gave), facts, failed }
}
