// Techs: cards that some of an archetype's lists play, and what a tech question can ask of them
// (docs/decklist-drilling.md, "Tech questions"). "What goes with it?" rests on a deck fact, and
// "What might it play?" on how many of the archetype's lists play each choice.

import type { CardDb } from '../../src/cards/db.ts'
import type { Card } from '../../src/cards/types.ts'
import type { SavedList } from '../decklists/standings.ts'
import { kindsOf, percent } from './counts.ts'
import {
  comesWith,
  type DeckFact,
  distinct,
  evolvesInto,
  type FactCard,
  factWhy,
  type FactLink,
  hiddenBeside,
  isCard,
  keyOf,
  playedCards,
  RARELY,
} from './facts.ts'

/** A tech is in this share of the archetype's distinct lists, */
const TECH_FROM = 0.05
/** to this share. A card in more is a usual one. */
const TECH_TO = 0.4
/** A card that comes with another is in this share of the lists with it, copied ones each time. */
const GOES_WITH = 0.8
/** An archetype almost never plays a card in this share of its lists or less. */
const ALMOST_NEVER = 0.01
/** A popular card is in this share of the distinct lists */
const POPULAR = 0.5
/** of this many archetypes, so no card that one archetype is known by. */
const POPULAR_IN = 2
const ROUNDING = 1e-9

export interface TechChoice {
  /** The print to show. */
  print: string
  name: string
  /** 0 to 1: of the archetype's lists, or of those with the card asked about, how many play it. */
  share: number
}

/** A choice, and how to tell whether a list plays it. */
interface Option extends TechChoice {
  key: string
  kind: Card['kind']
}

/** Something a tech question can ask of an archetype. */
export interface TechTopic {
  /** The card shown whose company is asked for. None for "What might it play?". */
  given?: { is: (card: Card) => boolean; name: string; saved: string; link: FactLink }
  /** The fact it rests on, for `given`. */
  fact?: DeckFact
  /** What the right choice is saved by: a name, or a kind's print. */
  card: string
  right: Option
  /** Every choice that can be offered as a wrong one, at least 3. */
  wrong: Option[]
  why: string
  /** Whether this card may be drawn for the cards shown: a usual one that gives nothing away. */
  shows: (card: Card) => boolean
}

/** The share of `lists` with each card, of its lists with `given` if there is one. */
type Shares = (card: string, given?: string) => number

function sharesOf(lists: SavedList[], db: CardDb): Shares {
  const plays = lists.map((l) => playedCards(l, db))
  const having = Map.groupBy(
    plays.flatMap((p) => [...p].map((key) => ({ key, p }))),
    (e) => e.key,
  )
  return (card, given) => {
    const of = given === undefined ? plays : (having.get(given) ?? []).map((e) => e.p)
    return of.length ? of.filter((p) => p.has(card)).length / of.length : 0
  }
}

const distinctLists = (lists: SavedList[], db: CardDb) => [...distinct(lists, db).values()]
const namesIn = (lists: SavedList[]) =>
  [...new Set(lists.flatMap((l) => l.cards.map((c) => c.name)))].sort()

/** The names without those another of them evolves from: a line is told by its last Pokémon. */
function lastOfLines(names: string[], db: CardDb): string[] {
  const cards = names.flatMap((n) => db.cardsByName(n))
  return names.filter((n) => {
    const [card] = db.cardsByName(n)
    return card && !cards.some((c) => evolvesInto(c, card.name, db))
  })
}

/** A popular card, by the name the lists write, with the print to show. */
export interface PopularCard {
  listName: string
  print: string
}

/** The cards popular in several archetypes, given the lists of each. */
export function popularCards(archetypes: SavedList[][], db: CardDb): PopularCard[] {
  const popularIn = new Map<string, number>()
  for (const lists of archetypes) {
    const share = sharesOf(distinctLists(lists, db), db)
    for (const name of namesIn(lists))
      if (share(name) >= POPULAR - ROUNDING) popularIn.set(name, (popularIn.get(name) ?? 0) + 1)
  }
  const names = [...popularIn].filter(([, n]) => n >= POPULAR_IN).map(([name]) => name)
  const all = archetypes.flat()
  return lastOfLines(names.sort(), db).flatMap((listName) => {
    const [print] = kindsOf(listName, all, db).shown
    return print ? [{ listName, print }] : []
  })
}

/**
 * What tech questions can ask of an archetype, from all its lists. A wrong choice must be rare both
 * among distinct lists and among every list played, so that no much-copied list makes it right.
 */
export function techTopics(
  lists: SavedList[],
  facts: DeckFact[],
  popular: PopularCard[],
  db: CardDb,
  /** Whether the archetype is named after this card, or pictured with it. */
  isItsOwn: (card: Card) => boolean,
): TechTopic[] {
  const ofDistinct = sharesOf(distinctLists(lists, db), db)
  const ofPlayed = sharesOf(lists, db)
  const isTech = (key: string) =>
    ofDistinct(key) >= TECH_FROM - ROUNDING && ofDistinct(key) <= TECH_TO + ROUNDING
  const usual = new Set(
    namesIn(lists)
      .filter((n) => ofDistinct(n) > TECH_TO + ROUNDING)
      .flatMap((n) => db.cardsByName(n)),
  )
  const option = (c: FactCard, print: string, given?: string): Option => ({
    print,
    name: c.label,
    share: ofPlayed(keyOf(c), given),
    key: keyOf(c),
    kind: db.cardOfPrint(print)!.kind,
  })
  const atMost = (cut: number, key: string, given?: string) =>
    ofDistinct(key, given) <= cut + ROUNDING && ofPlayed(key, given) <= cut + ROUNDING
  const named = (listName: string): FactCard => ({
    listName,
    label: db.cardsByName(listName)[0].name,
  })
  const techs = lastOfLines(namesIn(lists).filter(isTech), db).flatMap((listName) => {
    const [print] = kindsOf(listName, lists, db).shown
    return print ? [{ card: named(listName), print }] : []
  })
  const together = facts.filter((f) => f.way === 'together')

  const goesWith = together.flatMap((fact) =>
    fact.links.flatMap((link): TechTopic[] => {
      const { given, other } = link
      const key = keyOf(given)
      const share = ofPlayed(keyOf(other), key)
      if (!isTech(key) || share < GOES_WITH - ROUNDING) return []
      const having = ofPlayed(key)
      const without = (ofPlayed(keyOf(other)) - share * having) / (1 - having)
      const print = other.kind ?? kindsOf(other.listName, lists, db).shown[0]
      const right = option(other, print, key)
      const card = db.cardOfPrint(print)!
      const givenCard = given.kind ? db.cardOfPrint(given.kind)! : db.cardsByName(given.listName)[0]
      const hides = hiddenBeside(card, fact, db)
      return [
        {
          given: {
            is: isCard(given, db),
            name: given.label,
            saved: given.kind ?? givenCard.name,
            link,
          },
          fact,
          card: other.kind ?? card.name,
          right,
          wrong: techs
            .filter((t) => atMost(RARELY, keyOf(t.card), key))
            .map((t) => option(t.card, t.print, key)),
          why: factWhy(fact, link, share, without),
          shows: (c) => usual.has(c) && !hides(c),
        },
      ]
    }),
  )

  const others = popular
    .filter((p) => atMost(ALMOST_NEVER, p.listName))
    .map((p) => option(named(p.listName), p.print))
  /** What a tech comes with, and the other way round: how likely it is once one of those is seen. */
  const company = (fact: DeckFact, tech: FactCard): string => {
    const rest = fact.cards.filter((c) => keyOf(c) !== keyOf(tech))
    const chances = rest.map(
      (c, i) =>
        `${i ? 'if you see' : 'If you see'} ${c.label}, ${percent(ofPlayed(keyOf(tech), keyOf(c)))} ${i ? 'do' : `play ${tech.label}`}`,
    )
    const often = (c: FactCard) => percent(ofPlayed(keyOf(c), keyOf(tech)))
    return `${comesWith(fact, tech, often)} ${chances.join('; ')}.`
  }
  const mightPlay = techs.map(({ card: tech, print }): TechTopic => {
    const right = option(tech, print)
    const card = db.cardOfPrint(print)!
    // The whole group it brings, if a deck fact says it brings one.
    const fact = together.find((f) => f.links.some((l) => keyOf(l.given) === keyOf(tech)))
    const hides = hiddenBeside(card, fact, db)
    return {
      card: card.name,
      right,
      wrong: others,
      // How many play it shows on the choices (owner, 2026-12-22).
      why: fact ? company(fact, tech) : '',
      shows: (c) => usual.has(c) && !hides(c),
    }
  })
  // Greninja's lists rarely play Mega Greninja ex, but that reads as a trick (owner, 2026-12-22).
  return [...goesWith, ...mightPlay]
    .map((t) => ({ ...t, wrong: t.wrong.filter((w) => !isItsOwn(db.cardOfPrint(w.print)!)) }))
    .filter((t) => t.wrong.length >= 3)
}
