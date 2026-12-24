// What the drill commands read from disk: the tournaments saved by tools/deck-reading/fetch.mjs, and
// the card data.

import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import type { Source } from '../../src/drill/source.ts'
import { type ArchetypeIcons, isCurrentForm, type SavedTournament } from '../decklists/standings.ts'

/** Takes the repo's root. Empty when none are saved: the sheet then shows names alone. */
export function readIcons(root: string): ArchetypeIcons {
  const file = join(root, 'data/.cache/limitless-icons.json')
  return existsSync(file) ? (JSON.parse(readFileSync(file, 'utf8')) as ArchetypeIcons) : {}
}

/** What the page says the questions come from. */
export function sourceOf(tournaments: SavedTournament[]): Source {
  const dates = tournaments.map((t) => t.date.slice(0, 10)).sort()
  return {
    lists: tournaments.reduce((n, t) => n + t.lists.length, 0),
    tournaments: tournaments.length,
    from: dates[0],
    to: dates.at(-1)!,
  }
}

/** Takes the repo's root. Ends the program when there are no lists. */
export function readSaved(root: string): { tournaments: SavedTournament[]; db: CardDb } {
  const listsDir = join(root, 'data/.cache/limitless-api')
  const saved: unknown[] = existsSync(listsDir)
    ? readdirSync(listsDir)
        .filter((f) => f.endsWith('.json'))
        .sort()
        .map((f) => JSON.parse(readFileSync(join(listsDir, f), 'utf8')) as unknown)
    : []
  const tournaments = saved.filter(isCurrentForm)
  if (tournaments.length < saved.length)
    console.log(`${saved.length - tournaments.length} tournaments left out: saved in an older form`)
  if (!tournaments.length) {
    console.error('No lists to write questions from. Run: node tools/deck-reading/fetch.mjs')
    process.exit(1)
  }
  const cards = readFileSync(join(root, 'web/public/data/cards.json'), 'utf8')
  return { tournaments, db: new CardDb(JSON.parse(cards) as CardData) }
}
