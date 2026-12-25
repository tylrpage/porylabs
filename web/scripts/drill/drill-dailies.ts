// Writes two weeks of dailies (`daily.ts`) from the downloaded tournament lists, to
// `data/.cache/dailies.json` (not committed), which only `npm run dev` reads: to try others out. The site's
// come from `npm run drill-upload`. Fetch the lists first: node tools/deck-reading/fetch.mjs
//
//   npm run drill-dailies [-- --days 14 --seed 1]
//
// Starts from today. Another seed gives other questions.
import { parseArgs } from 'node:util'
import { dayOf } from '../../src/drill/daily.ts'
import { dailyWriter } from './daily.ts'
import { DAILIES_FILE, ROOT, saveDailies, servedDaily } from './files.ts'
import { readIcons, readSaved, sourceOf } from './savedLists.ts'

const { values } = parseArgs({
  options: {
    days: { type: 'string', default: '14' },
    seed: { type: 'string', default: '1' },
  },
})
const seed = Number(values.seed)
const { tournaments, db } = readSaved(ROOT)
const writer = dailyWriter(tournaments, db, readIcons(ROOT))
const { decks, ranks } = writer
const source = sourceOf(tournaments)
const dailies = writer.writeDailies(dayOf(Date.now()), Number(values.days), seed)
saveDailies({
  dailies: dailies.map((d) => servedDaily(d, decks, source)),
  decks,
  ranks,
  source,
  samples: writer.writeSamples(seed),
})
for (const { day, questions } of dailies)
  console.log(`${day}: ${questions.map((q) => `${q.type} ${q.archetype}`).join(', ')}`)
console.log(`${dailies.length} dailies, written to ${DAILIES_FILE}`)
