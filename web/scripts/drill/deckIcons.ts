// The Pokémon sprites shown beside a deck's name (docs/decklist-drilling.md, "Deck icons"): which ones, by
// PokéAPI's numbers, and their files. The sprites are © Nintendo / Creatures Inc. / GAME FREAK inc., not
// covered by porylabs' license, so they are never committed: a build downloads them.

import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import type { ArchetypeIcons } from '../decklists/standings.ts'

/** Each deck's sprites, by PokéAPI's numbers. */
export type DeckSprites = Record<string, number[]>

const WEB = fileURLToPath(new URL('../../', import.meta.url))
export const DECKS_FILE = join(WEB, 'src/drill/deckIcons.json')
const SPRITES_DIR = join(WEB, 'public/deck-icons')
/** A commit of PokeAPI/sprites, so a build always gets the same files. Newer Pokémon may need a newer one. */
const COMMIT = 'd7b009d97244ac1454f6ef44ed808ad5b9f8edab'
const SPRITES = `https://raw.githubusercontent.com/PokeAPI/sprites/${COMMIT}/sprites/pokemon`

/** Limitless's names of forms that PokéAPI names otherwise. */
const POKEAPI_NAMES: Record<string, string> = {
  'ogerpon-cornerstone': 'ogerpon-cornerstone-mask',
  'ogerpon-wellspring': 'ogerpon-wellspring-mask',
  'ogerpon-hearthflame': 'ogerpon-hearthflame-mask',
  'tauros-paldea': 'tauros-paldea-combat-breed',
}
/** Limitless's icon of the decks it calls "Other", which are never asked about. */
const NO_POKEMON = 'substitute'

/** Takes Limitless's icon names of each deck and PokéAPI's number of each Pokémon. `unknown` says each
 *  icon with no number, with its deck. */
export function spritesOfDecks(
  icons: ArchetypeIcons,
  numbers: Map<string, number>,
): { decks: DeckSprites; unknown: string[] } {
  const decks: DeckSprites = {}
  const unknown: string[] = []
  for (const deck of Object.keys(icons).sort()) {
    const names = icons[deck].filter((name) => name !== NO_POKEMON)
    const found = names.flatMap((name) => {
      const number = numbers.get(POKEAPI_NAMES[name] ?? name)
      if (number === undefined) unknown.push(`${deck}: ${name}`)
      return number ?? []
    })
    if (found.length) decks[deck] = found
  }
  return { decks, unknown }
}

export const readDeckSprites = (): DeckSprites =>
  JSON.parse(readFileSync(DECKS_FILE, 'utf8')) as DeckSprites

const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47])

async function download(number: number): Promise<void> {
  const url = `${SPRITES}/${number}.png`
  for (let tries = 1; ; tries++) {
    try {
      const response = await fetch(url, { signal: AbortSignal.timeout(20_000) })
      if (!response.ok) throw new Error(`${response.status}`)
      const bytes = Buffer.from(await response.arrayBuffer())
      if (!bytes.subarray(0, 4).equals(PNG)) throw new Error('not a PNG')
      const file = join(SPRITES_DIR, `${number}.png`)
      writeFileSync(`${file}.tmp`, bytes)
      renameSync(`${file}.tmp`, file)
      return
    } catch (e) {
      if (tries === 3) throw new Error(`${url}: ${String(e)}`, { cause: e })
      await new Promise((done) => setTimeout(done, tries * 1000))
    }
  }
}

/** Downloads the sprites that aren't here yet. Throws every one that couldn't be. */
export async function downloadSprites(decks: DeckSprites): Promise<number> {
  mkdirSync(SPRITES_DIR, { recursive: true })
  const missing = [...new Set(Object.values(decks).flat())].filter(
    (number) => !existsSync(join(SPRITES_DIR, `${number}.png`)),
  )
  const queue = [...missing]
  const failed: string[] = []
  const worker = async () => {
    for (let n = queue.shift(); n !== undefined; n = queue.shift())
      await download(n).catch((e: Error) => failed.push(e.message))
  }
  await Promise.all(Array.from({ length: 8 }, worker))
  if (failed.length) throw new Error(`Deck icons not downloaded:\n${failed.join('\n')}`)
  return missing.length
}
