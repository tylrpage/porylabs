// The Pokémon sprites beside deck names (deckIcons.ts).
//
//   npm run deck-icons
//
// lists the sprites of every deck in the tournament lists last fetched (node tools/deck-reading/fetch.mjs) in
// `src/drill/deckIcons.json`, to commit, and downloads them. New decks show their icons after a deploy.
//
// `--download` only downloads those listed that aren't here yet: a build does it, and fails without them.
// `--download --dev` goes on without them.
import { writeFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { DECKS_FILE, downloadSprites, readDeckSprites, spritesOfDecks } from './deckIcons.ts'
import { ROOT } from './files.ts'
import { readIcons } from './savedLists.ts'

const { values } = parseArgs({
  options: {
    download: { type: 'boolean', default: false },
    dev: { type: 'boolean', default: false },
  },
})

/** PokéAPI's number of each Pokémon and form. A name alone is its usual form (Toxtricity). */
async function pokemonNumbers(): Promise<Map<string, number>> {
  const numbers = new Map<string, number>()
  for (const list of ['pokemon-species', 'pokemon']) {
    const response = await fetch(`https://pokeapi.co/api/v2/${list}?limit=10000`)
    if (!response.ok) throw new Error(`PokéAPI's ${list}: ${response.status}`)
    const { results } = (await response.json()) as { results: { name: string; url: string }[] }
    for (const { name, url } of results) numbers.set(name, Number(url.split('/').at(-2)))
  }
  return numbers
}

if (!values.download) {
  const icons = readIcons(ROOT)
  if (!Object.keys(icons).length) {
    console.error('No decks to list. Run: node tools/deck-reading/fetch.mjs')
    process.exit(1)
  }
  const { decks, unknown } = spritesOfDecks(icons, await pokemonNumbers())
  // One deck a line, as Prettier has it. Those listed before stay.
  const all = { ...readDeckSprites(), ...decks }
  const lines = Object.keys(all)
    .sort()
    .map((deck) => `  ${JSON.stringify(deck)}: [${all[deck].join(', ')}]`)
  writeFileSync(DECKS_FILE, `{\n${lines.join(',\n')}\n}\n`)
  console.log(`${lines.length} decks listed in ${DECKS_FILE}`)
  if (unknown.length) console.log(`No sprite for:\n${unknown.join('\n')}`)
}
try {
  const count = await downloadSprites(readDeckSprites())
  if (count) console.log(`${count} deck icons downloaded`)
} catch (e) {
  console.error((e as Error).message)
  if (!values.dev) process.exit(1)
}
