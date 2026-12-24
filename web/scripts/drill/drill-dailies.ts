// Writes two weeks of dailies (`daily.ts`) from the downloaded tournament lists, to
// `data/.cache/dailies.json` (not committed), which `npm run dev` serves to the Decklist drilling page.
// Fetch the lists first: node tools/deck-reading/fetch.mjs
//
//   npm run drill-dailies [-- --days 14 --seed 1]
//
// Starts from today. Another seed gives other questions.
import { renameSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { type DailyFile, dayOf } from '../../src/drill/daily.ts'
import { dailyWriter } from './daily.ts'
import { readIcons, readSaved, sourceOf } from './savedLists.ts'

const root = join(dirname(fileURLToPath(import.meta.url)), '../../..')
const { values } = parseArgs({
  options: {
    days: { type: 'string', default: '14' },
    seed: { type: 'string', default: '1' },
  },
})
const seed = Number(values.seed)
const { tournaments, db } = readSaved(root)
const icons = readIcons(root)
const { ranks, decks, writeDailies, writeSamples } = dailyWriter(tournaments, db, icons)
const made: DailyFile = {
  dailies: writeDailies(dayOf(Date.now()), Number(values.days), seed),
  decks,
  icons: Object.fromEntries(decks.map((deck) => [deck, icons[deck] ?? []])),
  ranks,
  source: sourceOf(tournaments),
  samples: writeSamples(seed),
}
const file = join(root, 'data/.cache/dailies.json')
// Beside the file first, so a crash midway leaves the last ones.
writeFileSync(`${file}.tmp`, `${JSON.stringify(made)}\n`)
renameSync(`${file}.tmp`, file)
for (const { day, questions } of made.dailies)
  console.log(`${day}: ${questions.map((q) => `${q.type} ${q.archetype}`).join(', ')}`)
console.log(`${made.dailies.length} dailies, written to ${file}`)
