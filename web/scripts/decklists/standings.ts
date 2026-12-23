// Reads a tournament's standings from Limitless's public API (play.limitlesstcg.com/api) into
// the lists saved for decklist drilling (docs/decklist-drilling.md). Only the fields named here
// are copied, so player names and handles never reach a file. Used by tools/deck-reading/.

import type { CardDb } from '../../src/cards/db.ts'
import { printId } from '../../src/cards/ids.ts'
import type { Card } from '../../src/cards/types.ts'

export interface ApiCard {
  count: number
  name: string
  set: string
  number: string
}

/** Limitless's icon names by archetype name: "Alakazam Dudunsparce" → alakazam, dudunsparce. */
export type ArchetypeIcons = Record<string, string[]>

/** One player's standing, as the API sends it. It has more fields, all about the player. */
export interface ApiStanding {
  placing: number
  deck?: { name?: string; icons?: string[]; [other: string]: unknown }
  decklist?: Record<string, ApiCard[]>
  [other: string]: unknown
}

export interface SavedCard {
  /** As Limitless writes it ("Fire Energy", where cards.json has "Basic Fire Energy"). */
  name: string
  /** The print played, as a print ID ("TEF-128"). Look its card up with `cardOf`. */
  print: string
  count: number
}

export interface SavedList {
  placing: number
  /** Limitless's name for the archetype. */
  archetype: string | null
  cards: SavedCard[]
}

/** Bump when the saved form changes: files in another form are fetched again. */
const FORM = 2

export interface SavedTournament {
  form: typeof FORM
  date: string
  players: number
  lists: SavedList[]
}

/** Whether a saved file's JSON is in the current form. The first form had no `form` or prints. */
export function isCurrentForm(saved: unknown): saved is SavedTournament {
  return (saved as Partial<SavedTournament> | null)?.form === FORM
}

/**
 * The card a saved print belongs to. Undefined when the card data doesn't have the print, or
 * has a card of another name there: two sets can share a code (data/README.md, `excludeSets`).
 */
export function cardOf({ name, print }: SavedCard, db: CardDb): Card | undefined {
  const card = db.cardOfPrint(print)
  return card && db.cardsByName(name).includes(card) ? card : undefined
}

/** The icons of every archetype in a tournament's standings. */
export function archetypeIcons(standings: ApiStanding[]): ArchetypeIcons {
  const icons: ArchetypeIcons = {}
  for (const { deck } of standings) if (deck?.name && deck.icons) icons[deck.name] = deck.icons
  return icons
}

/** Copies of each name, all prints and kinds together. */
export function countsByName(cards: SavedCard[]): Record<string, number> {
  const counts: Record<string, number> = {}
  for (const { name, count } of cards) counts[name] = (counts[name] ?? 0) + count
  return counts
}

/**
 * A tournament's 60-card lists in the saved form, and the prints that don't resolve to a card
 * ("Dunsparce ZZZ-999"), each once. Lists with such a print are kept.
 */
export function readStandings(
  date: string,
  standings: ApiStanding[],
  db: CardDb,
): { saved: SavedTournament; unknown: string[] } {
  const unknown = new Set<string>()
  const lists: SavedList[] = []
  for (const { placing, deck, decklist } of standings) {
    if (!decklist) continue
    const cards = Object.values(decklist)
      .flat()
      .map(({ name, set, number, count }) => ({
        name,
        print: db.printByCode(set, number) ?? printId(set, number),
        count,
      }))
    if (cards.reduce((n, c) => n + c.count, 0) !== 60) continue
    for (const c of cards) if (!cardOf(c, db)) unknown.add(`${c.name} ${c.print}`)
    lists.push({ placing, archetype: deck?.name ?? null, cards })
  }
  return { saved: { form: FORM, date, players: standings.length, lists }, unknown: [...unknown] }
}
