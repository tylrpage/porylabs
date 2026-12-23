// Deck facts (docs/decklist-drilling.md): how one card in a deck changes the odds of another within
// an archetype. Found in the older distinct lists, and kept only when newer lists they weren't found
// in bear them out. Also what a count question can ask because of one, and because a deck plays at
// most one ACE SPEC, which is a rule and no fact.

import type { CardDb } from '../../src/cards/db.ts'
import type { Card } from '../../src/cards/types.ts'
import {
  cardOf,
  countsByName,
  type SavedList,
  type SavedTournament,
} from '../decklists/standings.ts'
import {
  type CountShare,
  countsText,
  kindLabel,
  kindsOf,
  MOST_CARD_COUNTS,
  MOST_ENERGY_COUNTS,
  percent,
  rightCounts,
  spreadOf,
} from './counts.ts'
import { ENOUGH_ENTRIES, isArchetype, newestDate, RECENT_DAYS } from './model.ts'

/** A card changes another's odds a lot when it moves them this far, */
const MOVES = 0.35
/** to this or less, */
export const RARELY = 0.12
/** or to this or more. */
const NEARLY_ALWAYS = 0.92
/** Different older lists with the card, for a fact to rest on. */
const ENOUGH_LISTS = 15
/** Newer lists bear a link out when this many different ones have the card, */
const ENOUGH_NEWER = 5
/** the odds still move this far the same way, */
const STILL_MOVES = 0.2
/** and still end at this or less, or at 1 less this or more. */
const STILL_RARELY = 0.2
const ROUNDING = 1e-9
/** Archetypes that count together with every one named after them and a partner. */
const BUILDS_TOGETHER = ['Dragapult']
const DAY = 864e5

/** The archetype whose lists a deck's facts come from: its own, but one for all Dragapult builds. */
export const factArchetype = (archetype: string): string =>
  BUILDS_TOGETHER.find((name) => archetype.startsWith(`${name} `)) ?? archetype

/** A card a fact is about: every kind of its name, or one kind. */
export interface FactCard {
  /** The name as the lists write it. */
  listName: string
  /** The print of the one kind it is about. */
  kind?: string
  /** What the why calls it: "Boss's Orders", "Teleporter Abra". */
  label: string
}

/** How often lists with one card play another, among different lists. */
export interface Evidence {
  /** Lists with the first card. */
  lists: number
  /** 0 to 1: those that play the other. */
  share: number
  /** All the archetype's lists. */
  of: number
  /** 0 to 1: those that play the other. */
  all: number
}

/** One card changing the odds of another. */
export interface FactLink {
  given: FactCard
  other: FactCard
  older: Evidence
  newer: Evidence
}

export interface DeckFact {
  archetype: string
  /** Whether its cards come together, or rarely are in one deck. */
  way: 'together' | 'apart'
  /** All its cards, each once. */
  cards: FactCard[]
  /** What it says of two cards at a time. An evolution line is told by its last Pokémon. */
  links: FactLink[]
}

export const keyOf = (c: FactCard) => (c.kind ? `${c.listName}#${c.kind}` : c.listName)

/** Whether one of the two evolves into the other, over any number of steps. */
function inOneLine(a: Card, b: Card, db: CardDb): boolean {
  return evolvesInto(a, b.name, db) || evolvesInto(b, a.name, db)
}

/** Whether `card` comes, over any number of steps, from the Pokémon named `from`. */
export function evolvesInto(card: Card, from: string, db: CardDb): boolean {
  if (card.kind !== 'pokemon' || !card.evolvesFrom) return false
  if (card.evolvesFrom === from) return true
  return db.cardsByName(card.evolvesFrom).some((c) => evolvesInto(c, from, db))
}

/** Every card a list plays, by `keyOf`: its names, and each kind of them. */
export const playedCards = (list: SavedList, db: CardDb): Set<string> =>
  new Set(
    list.cards.flatMap((saved) => {
      const card = cardOf(saved, db)
      return card ? [saved.name, `${saved.name}#${card.id}`] : []
    }),
  )

/** The fact cards each list plays: its names, and the kinds of those with several in `lists`. */
function factCards(lists: SavedList[], db: CardDb): { cards: FactCard[]; plays: Set<string>[] } {
  const kinds = new Map<string, Set<Card>>()
  for (const list of lists)
    for (const saved of list.cards) {
      const card = cardOf(saved, db)
      if (card) kinds.set(saved.name, (kinds.get(saved.name) ?? new Set()).add(card))
    }
  const cards = new Map<string, FactCard>()
  const add = (card: FactCard) => cards.set(keyOf(card), card)
  for (const [listName, all] of [...kinds].sort(([a], [b]) => (a < b ? -1 : 1))) {
    const { name } = [...all][0]
    add({ listName, label: name })
    if (all.size < 2) continue
    for (const kind of [...all].sort((a, b) => (a.id < b.id ? -1 : 1))) {
      const others = [...all].filter((c) => c !== kind)
      add({ listName, kind: kind.id, label: `${kindLabel(kind, others, db)} ${name}` })
    }
  }
  const plays = lists.map((list) => playedCards(list, db))
  return { cards: [...cards.values()], plays }
}

/** Lists with the same cards and copies of each, by kind, once. */
export function distinct(lists: SavedList[], db: CardDb): Map<string, SavedList> {
  const byKey = new Map<string, SavedList>()
  for (const list of lists) {
    const copies: Record<string, number> = {}
    for (const saved of list.cards) {
      const kind = `${saved.name}#${cardOf(saved, db)?.id ?? ''}`
      copies[kind] = (copies[kind] ?? 0) + saved.count
    }
    const key = Object.keys(copies)
      .sort()
      .map((k) => `${copies[k]} ${k}`)
      .join('|')
    if (!byKey.has(key)) byKey.set(key, list)
  }
  return byKey
}

/** Counts how often two cards share a list. */
function counter(cards: FactCard[], plays: Set<string>[]) {
  const listsOf = new Map(cards.map((c) => [keyOf(c), plays.filter((p) => p.has(keyOf(c)))]))
  const lists = (c: FactCard) => listsOf.get(keyOf(c)) ?? []
  return (given: FactCard, other: FactCard): Evidence => {
    const having = lists(given)
    const both = having.filter((p) => p.has(keyOf(other))).length
    return {
      lists: having.length,
      share: having.length ? both / having.length : 0,
      of: plays.length,
      all: plays.length ? lists(other).length / plays.length : 0,
    }
  }
}

/** Which way a card moves another's odds, if by enough and far enough. */
function wayOf({ lists, share, all }: Evidence): DeckFact['way'] | undefined {
  if (lists < ENOUGH_LISTS || Math.abs(share - all) < MOVES - ROUNDING) return undefined
  if (share >= NEARLY_ALWAYS - ROUNDING) return 'together'
  return share <= RARELY + ROUNDING ? 'apart' : undefined
}

function bornOut(way: DeckFact['way'], { lists, share, all }: Evidence): boolean {
  const toward = way === 'together' ? share : 1 - share
  const moved = way === 'together' ? share - all : all - share
  return (
    lists >= ENOUGH_NEWER &&
    toward >= 1 - STILL_RARELY - ROUNDING &&
    moved >= STILL_MOVES - ROUNDING
  )
}

/** One archetype's facts, and how many links the newer lists didn't bear out. */
function factsOf(
  archetype: string,
  olderLists: SavedList[],
  newerLists: SavedList[],
  db: CardDb,
): { facts: DeckFact[]; failed: number } {
  const { cards, plays } = factCards(olderLists, db)
  const inOlder = counter(cards, plays)
  const inNewer = counter(cards, factCards(newerLists, db).plays)
  const cardFor = (c: FactCard) => db.cardOfPrint(c.kind ?? '') ?? db.cardsByName(c.listName)[0]
  const known = new Map(cards.map((c) => [keyOf(c), cardFor(c)]))
  const card = (c: FactCard) => known.get(keyOf(c))!
  const enough = cards.filter((c) => inOlder(c, c).lists >= ENOUGH_LISTS)

  type Found = FactLink & { way: DeckFact['way'] }
  const found = new Map<string, Found>()
  const linkKey = (given: string, other: string) => `${given}|${other}`
  for (const given of enough)
    for (const other of cards) {
      if (given.listName === other.listName) continue
      const older = inOlder(given, other)
      const way = wayOf(older)
      if (!way || (card(given).aceSpec && card(other).aceSpec)) continue
      if (inOneLine(card(given), card(other), db)) continue
      const link = { given, other, older, newer: inNewer(given, other), way }
      found.set(linkKey(keyOf(given), keyOf(other)), link)
    }
  const all = [...found.values()]
  // A kind says nothing its name doesn't say already, on either side.
  const saidByName = ({ given, other, way }: Found) =>
    [
      [given.listName, keyOf(other)],
      [keyOf(given), other.listName],
      [given.listName, other.listName],
    ].some(([g, o]) => {
      const byName = found.get(linkKey(g, o))
      const isItself = g === keyOf(given) && o === keyOf(other)
      return !isItself && byName?.way === way
    })
  // "Plays this kind" already says that it doesn't play the other.
  const saidByOtherKind = ({ given, other, way }: Found) =>
    way === 'apart' &&
    other.kind !== undefined &&
    all.some(
      (l) =>
        l.way === 'together' &&
        keyOf(l.given) === keyOf(given) &&
        l.other.listName === other.listName,
    )
  const told = all.filter((l) => !saidByName(l) && !saidByOtherKind(l))
  const held = told.filter((l) => bornOut(l.way, l.newer))

  // Cards that nearly always come with each other, both ways, evolution lines too.
  const mutual = (a: FactCard, b: FactCard) =>
    a.listName !== b.listName &&
    wayOf(inOlder(a, b)) === 'together' &&
    wayOf(inOlder(b, a)) === 'together'
  const groups: FactCard[][] = []
  const ends = new Map(held.flatMap((l) => [l.given, l.other]).map((c) => [keyOf(c), c]))
  for (const c of ends.values()) {
    const group = groups.find((g) => g.every((member) => mutual(member, c)))
    if (group) group.push(c)
    else groups.push([c])
  }
  const groupOf = (c: FactCard) => groups.findIndex((g) => g.includes(ends.get(keyOf(c))!))

  // Together: all that a group of cards brings is one fact. Apart: each two groups are one.
  const byFact = Map.groupBy(held, ({ way, given, other }) =>
    way === 'together'
      ? `together ${groupOf(given)}`
      : `apart ${[groupOf(given), groupOf(other)].sort((a, b) => a - b).join(' ')}`,
  )
  const facts = [...byFact.values()].map((links): DeckFact => {
    const isLast = (c: FactCard, rivals: FactCard[]) =>
      !rivals.some((r) => evolvesInto(card(r), card(c).name, db))
    const same = (a: FactCard, b: FactCard) => keyOf(a) === keyOf(b)
    const byGiven = links.filter((l) =>
      isLast(
        l.given,
        links.filter((r) => same(r.other, l.other)).map((r) => r.given),
      ),
    )
    const lasts = byGiven.filter((l) =>
      isLast(
        l.other,
        byGiven.filter((r) => same(r.given, l.given)).map((r) => r.other),
      ),
    )
    const members = new Map(links.flatMap((l) => [l.given, l.other]).map((c) => [keyOf(c), c]))
    return {
      archetype,
      way: links[0].way,
      cards: [...members.values()],
      links: lasts.map(({ given, other, older, newer }) => ({ given, other, older, newer })),
    }
  })
  // The same cards found from two sides are one fact.
  const merged = new Map<string, DeckFact>()
  for (const fact of facts) {
    const key = `${fact.way} ${fact.cards.map(keyOf).sort().join('|')}`
    const known = merged.get(key)
    if (known) known.links.push(...fact.links)
    else merged.set(key, fact)
  }
  return { facts: [...merged.values()], failed: told.length - held.length }
}

/**
 * The deck facts of every archetype with enough entries to ask about, by archetype. `failed` counts
 * the links, a card and another it changes the odds of, that newer lists didn't bear out.
 */
export function findFacts(
  tournaments: SavedTournament[],
  db: CardDb,
): { facts: DeckFact[]; failed: number } {
  const recent = newestDate(tournaments) - RECENT_DAYS * DAY
  const entries = tournaments.flatMap(({ date, lists }) =>
    lists.map((list) => ({ list, newer: Date.parse(date) >= recent })),
  )
  const byArchetype = Map.groupBy(entries, ({ list }) =>
    isArchetype(list.archetype) ? factArchetype(list.archetype) : null,
  )
  const facts: DeckFact[] = []
  let failed = 0
  for (const [archetype, all] of [...byArchetype].sort(([a], [b]) => (`${a}` < `${b}` ? -1 : 1))) {
    if (archetype === null || all.length < ENOUGH_ENTRIES) continue
    const of = (newer: boolean) =>
      distinct(
        all.filter((e) => e.newer === newer).map((e) => e.list),
        db,
      )
    const older = of(false)
    // A newer copy of an older list is no new evidence.
    const newer = [...of(true)].filter(([key]) => !older.has(key)).map(([, list]) => list)
    const made = factsOf(archetype, [...older.values()], newer, db)
    facts.push(...made.facts)
    failed += made.failed
  }
  return { facts, failed }
}

/** Something a count question can ask of a list because of another card it plays. */
export interface FactTopic {
  /** Whether this is the card shown that changes the usual count. */
  isGiven: (card: Card) => boolean
  /** What it is saved by: a name, or a kind's print. */
  otherCard: string
  /** The name counted. */
  card: string
  /** Whether only the kind in `kinds` is counted, not every kind of the name. */
  oneKind: boolean
  /** A print of each kind counted. */
  kinds: string[]
  answers: number[]
  why: string
  spread: CountShare[]
  /** The fact, and what it says of these two cards. None for the rule on ACE SPECs. */
  fact?: DeckFact
  link?: FactLink
  /** Whether this card, shown beside the given one, would give the count away. */
  hides: (card: Card) => boolean
  /** The list's own count, if it plays the given card. */
  ownCount: (list: SavedList) => number | undefined
}

const copiesOf = (c: FactCard, list: SavedList, db: CardDb): number =>
  c.kind === undefined
    ? (countsByName(list.cards)[c.listName] ?? 0)
    : list.cards
        .filter((s) => s.name === c.listName && cardOf(s, db)?.id === c.kind)
        .reduce((n, s) => n + s.count, 0)

const listed = (names: string[]) => `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`

/** Whether a card is the one a fact is about. */
export const isCard =
  (c: FactCard, db: CardDb) =>
  (card: Card): boolean =>
    c.kind ? c.kind === card.id : db.cardsByName(c.listName).includes(card)

/** Whether a card shown would give `asked` away: itself, its evolution line, or the fact's others. */
export const hiddenBeside =
  (asked: Card, fact: DeckFact | undefined, db: CardDb) =>
  (card: Card): boolean =>
    card.name === asked.name ||
    inOneLine(card, asked, db) ||
    !!fact?.cards.some((c) => isCard(c, db)(card))

/** "In Mega Rayquaza decks, Terapagos ex comes with Glass Trumpet and Area Zero Underdepths." */
export function comesWith({ archetype, cards }: DeckFact, given: FactCard): string {
  const rest = cards.filter((c) => keyOf(c) !== keyOf(given)).map((c) => c.label)
  return `In ${archetype} decks, ${given.label} comes with ${rest.length > 1 ? listed(rest) : rest[0]}.`
}

/** A fact in words, for two of its cards: how many of the lists with the first play the other,
 *  against how many of those without it. Names the whole group when more than two come together. */
export function factWhy(
  fact: DeckFact,
  { given, other }: Pick<FactLink, 'given' | 'other'>,
  share: number,
  without: number,
): string {
  const { archetype, way, cards } = fact
  const often = way === 'together' ? 'nearly always' : 'rarely'
  const group = way === 'together' && cards.length > 2 ? `${comesWith(fact, given)} ` : ''
  return `${group}${archetype} decks with ${given.label} ${often} play ${other.label}: ${percent(share)}, against ${percent(without)} without it.`
}

/**
 * What an archetype's facts let a count question ask, from all its lists, copied ones each time: a
 * link whose card leaves few enough right counts, other ones than the archetype's usual.
 */
export function factTopics(lists: SavedList[], facts: DeckFact[], db: CardDb): FactTopic[] {
  const known = new Map<string, number[]>()
  /** Each list's copies of the card, in the order of `lists`. */
  const copiesIn = (c: FactCard): number[] => {
    const copies = known.get(keyOf(c)) ?? lists.map((l) => copiesOf(c, l, db))
    known.set(keyOf(c), copies)
    return copies
  }
  const share = (copies: number[]) => copies.filter((n) => n > 0).length / copies.length
  const topic = (
    given: FactCard,
    other: FactCard,
    about: { fact: DeckFact; link: FactLink } | undefined,
    whyOf: (copies: number[], answers: number[], share: number) => string,
  ): FactTopic[] => {
    const cards = other.kind ? [db.cardOfPrint(other.kind)!] : [...db.cardsByName(other.listName)]
    const [counted] = cards
    const givenCard = given.kind ? db.cardOfPrint(given.kind) : db.cardsByName(given.listName)[0]
    if (!counted || !givenCard) return []
    const widest =
      counted.kind === 'energy' && counted.basic ? MOST_ENERGY_COUNTS : MOST_CARD_COUNTS
    const withGiven = copiesIn(given)
    const copies = copiesIn(other).filter((_, i) => withGiven[i] > 0)
    const right = copies.length ? rightCounts(copies, widest) : undefined
    if (!right) return []
    // Whether it is played must be as the fact says in these lists too.
    if (right.counts[0] > 0 !== (about?.fact.way === 'together')) return []
    const usual = rightCounts(copiesIn(other), widest)
    if (usual && usual.counts.join() === right.counts.join()) return []
    return [
      {
        isGiven: isCard(given, db),
        otherCard: given.kind ?? givenCard.name,
        card: counted.name,
        oneKind: other.kind !== undefined,
        kinds: other.kind ? [other.kind] : kindsOf(other.listName, lists, db).shown,
        answers: right.counts,
        why: whyOf(copies, right.counts, right.share),
        spread: spreadOf(copies),
        ...about,
        hides: hiddenBeside(counted, about?.fact, db),
        ownCount: (list) => (copiesOf(given, list, db) > 0 ? copiesOf(other, list, db) : undefined),
      },
    ]
  }

  const ofFacts = facts.flatMap((fact) =>
    fact.links.flatMap((link) => {
      const { given, other } = link
      const withGiven = copiesIn(given)
      const lacking = copiesIn(other).filter((_, i) => withGiven[i] === 0)
      return topic(given, other, { fact, link }, (copies, answers, held) => {
        const count = answers[0]
          ? ` With it, ${percent(held)} play ${answers.length === 1 ? 'exactly ' : ''}${countsText(answers)}.`
          : ''
        return `${factWhy(fact, link, share(copies), share(lacking))}${count}`
      })
    }),
  )
  const aceSpecs = [...new Set(lists.flatMap((l) => l.cards.map((c) => c.name)))]
    .sort()
    .flatMap((listName): FactCard[] => {
      const [card] = db.cardsByName(listName)
      return card?.aceSpec ? [{ listName, label: card.name }] : []
    })
  const ofRule = aceSpecs.flatMap((given) =>
    aceSpecs
      .filter((other) => other !== given)
      .flatMap((other) =>
        topic(
          given,
          other,
          undefined,
          () => `A deck can play only one ACE SPEC card, and this one plays ${given.label}.`,
        ),
      ),
  )
  return [...ofFacts, ...ofRule]
}
