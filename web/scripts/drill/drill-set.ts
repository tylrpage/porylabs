// Writes the set of drill questions for a day (`set.ts`) from the downloaded tournament lists, to
// `data/.cache/drill-set.json` (not committed), and says what is in it. A set with too little in it
// is refused, and the last one stays. Fetch the lists first: node tools/deck-reading/fetch.mjs
//
//   npm run drill-set [-- --seed 1]
//
// Each day has its own seed if none is given, so running it again that day gives the same set.
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { readIcons, readSaved } from './savedLists.ts'
import { reportText, writeSet } from './set.ts'

const root = join(dirname(fileURLToPath(import.meta.url)), '../../..')
const day = new Date().toISOString().slice(0, 10)
const { values } = parseArgs({
  options: { seed: { type: 'string', default: day.replaceAll('-', '') } },
})

const { tournaments, db } = readSaved(root)
const file = join(root, 'data/.cache/drill-set.json')
const wrote = writeSet(file, tournaments, db, {
  day,
  seed: Number(values.seed),
  icons: readIcons(root),
})
if ('refused' in wrote) {
  console.error(`No new set: ${wrote.refused} The last one, if there is one, is unchanged.`)
  process.exit(1)
}
console.log(reportText(wrote.report))
console.log(`${(wrote.bytes / 1e6).toFixed(1)} MB, written to ${file}`)
