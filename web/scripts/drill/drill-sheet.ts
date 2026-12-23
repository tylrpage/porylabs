// Writes drill questions from the downloaded tournament lists and serves them on a local page
// (`sheet.ts`) for the owner to judge. Fetch the lists first: node tools/deck-reading/fetch.mjs
//
//   npm run drill-sheet [-- --count 20 --seed 1 --port 5190]
//
// `count` is of each sort: archetype questions by difficulty, mulligan questions, card counts, Energy counts,
// counts from a deck fact, and both tech questions.
// Another seed gives other questions. Bad marks and their notes go to `drill-marks.json` at the
// repo's root (not committed).
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { SORTS, writeQuestions } from './questions.ts'
import { readIcons, readSaved } from './savedLists.ts'
import { sheetServer } from './sheet.ts'

const root = join(dirname(fileURLToPath(import.meta.url)), '../../..')
const { values } = parseArgs({
  options: {
    count: { type: 'string', default: '20' },
    seed: { type: 'string', default: '1' },
    port: { type: 'string', default: '5190' },
  },
})
const [count, seed, port] = [values.count, values.seed, values.port].map(Number)

const { tournaments, db } = readSaved(root)
const icons = readIcons(root)
const { questions, gave, facts, failed } = writeQuestions(tournaments, db, { seed, count, icons })
console.log('Questions each archetype gave, of the times it was picked:')
for (const g of gave)
  console.log(
    `  ${g.archetype}: ${SORTS.map((s) => `${s} ${g[s].made} of ${g[s].tried}`).join(', ')}`,
  )
console.log(`${facts.length} deck facts. Newer lists did not bear out ${failed} more links.`)
const marks = join(root, 'drill-marks.json')
sheetServer(questions, facts, db, marks, icons).listen(port, '127.0.0.1', () => {
  console.log(`${questions.length} questions from ${tournaments.length} tournaments`)
  console.log(`Open http://localhost:${port}/ (Ctrl+C to stop). Marks are saved in ${marks}`)
})
