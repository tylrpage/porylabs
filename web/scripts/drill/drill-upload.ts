// Writes a new set (`set.ts`) and the dailies to come (`daily.ts`) from the downloaded tournament lists, and
// uploads both to the drills database, where the site reads them: no deploy is needed. If the set is
// refused, or anything else fails, nothing changes there. A daily already handed out somewhere in the
// world is never changed, and the new ones repeat nothing of the last two weeks. Fetch the lists first:
// node tools/deck-reading/fetch.mjs
//
//   npm run drill-upload [-- --days 14 --seed 20261224 --local [--persist-to <dir>]]
//
// `--local` fills wrangler's local copy instead. The dev server's files are written too, with the
// same questions, so /dev/decklist-drilling shows what is coming.
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { firstDate, lastDate } from '../../functions/_lib/drill.ts'
import { dayAfter, type ServedDaily } from '../../src/drill/daily.ts'
import { dailyWriter, type Lesson } from './daily.ts'
import { readDeckSprites } from './deckIcons.ts'
import { ROOT, saveDailies, servedDaily, SET_FILE } from './files.ts'
import { readIcons, readSaved, sourceOf } from './savedLists.ts'
import { type DrillSet, reportText, writeSet } from './set.ts'
import { uploadStatements } from './upload.ts'

const now = Date.now()
const day = new Date(now).toISOString().slice(0, 10)
const { values } = parseArgs({
  options: {
    /** Dailies after the last date it is anywhere now. */
    days: { type: 'string', default: '14' },
    seed: { type: 'string', default: day.replaceAll('-', '') },
    local: { type: 'boolean', default: false },
    'persist-to': { type: 'string' },
  },
})
const seed = Number(values.seed)

const WEB = fileURLToPath(new URL('../../', import.meta.url))
const where = values.local ? 'the local copy' : 'porylabs-drills'

/** Runs wrangler on the database; the rows of the first statement. */
function execute<Row>(...what: string[]): Row[] {
  const args = [
    join(WEB, 'node_modules/wrangler/bin/wrangler.js'),
    ...['d1', 'execute', 'porylabs-drills', values.local ? '--local' : '--remote'],
    ...(values['persist-to'] ? ['--persist-to', values['persist-to']] : []),
    ...['--json', '--yes', ...what],
  ]
  const out = execFileSync(process.execPath, args, {
    cwd: WEB,
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  const [first] = JSON.parse(out.slice(out.indexOf('['))) as { results: Row[] }[]
  return first.results
}

// First, so a database that can't be reached is known before the minutes of writing.
const there = execute<{ day: string; body: string; lessons: string }>(
  '--command',
  'SELECT day, body, lessons FROM dailies ORDER BY day',
)
const last = lastDate(now)
const handedOut = there.filter((d) => d.day <= last)

const { tournaments, db } = readSaved(ROOT)
const icons = readIcons(ROOT)
const source = sourceOf(tournaments)
console.log(`From ${source.lists} lists, ${source.from} to ${source.to}.`)
const wrote = writeSet(SET_FILE, tournaments, db, { day, seed, icons })
if ('refused' in wrote) {
  console.error(`Nothing uploaded: ${wrote.refused} The site keeps the questions it has.`)
  process.exit(1)
}
console.log(reportText(wrote.report))
const set = JSON.parse(readFileSync(SET_FILE, 'utf8')) as DrillSet

const sprites = readDeckSprites()
const noIcons = set.decks.filter((deck) => !sprites[deck])
if (noIcons.length)
  console.log(
    `Shown with no icons: ${noIcons.join(', ')}. For them: npm run deck-icons, commit, deploy.`,
  )

const writer = dailyWriter(tournaments, db, icons)
const first = firstDate(now)
const until = dayAfter(last, Number(values.days))
let days = 1
while (dayAfter(first, days - 1) < until) days++
const kept = new Map(handedOut.map((d) => [d.day, JSON.parse(d.lessons) as Lesson[]]))
const written = writer.writeDailies(first, days, seed, kept)
const dailies = written.map((d) => ({
  daily: servedDaily(d, writer.decks, source),
  lessons: d.lessons,
}))
saveDailies({
  dailies: [
    ...handedOut.filter((d) => d.day >= first).map((d) => JSON.parse(d.body) as ServedDaily),
    ...dailies.map((d) => d.daily),
  ].sort((a, b) => (a.day < b.day ? -1 : 1)),
  decks: writer.decks,
  ranks: writer.ranks,
  source,
  samples: writer.writeSamples(seed),
})

const dir = mkdtempSync(join(tmpdir(), 'porylabs-drills-'))
try {
  const file = join(dir, 'upload.sql')
  const sql = uploadStatements({ id: now, set, dailies }).join(';\n')
  writeFileSync(file, `${sql};\n`)
  console.log(`Uploading ${(Buffer.byteLength(sql) / 1e6).toFixed(1)} MB to ${where}…`)
  execute('--file', file)
} finally {
  rmSync(dir, { recursive: true, force: true })
}
// What is there now, not what was meant to be.
const [check] = execute<{ id: number; questions: number; until: string }>(
  '--command',
  `SELECT (SELECT MAX(id) FROM sets) AS id, (SELECT COUNT(*) FROM questions WHERE set_id = ${now}) AS questions, (SELECT MAX(day) FROM dailies) AS until`,
)
if (check.id !== now || check.questions !== set.questions.length) {
  console.error(`The upload isn't all there: ${JSON.stringify(check)}`)
  process.exit(1)
}
console.log(
  `In ${where}: a set of ${check.questions} questions, and dailies up to ${check.until}. ` +
    `Left as they were: ${[...kept.keys()].filter((d) => d >= first).join(', ') || 'none'}. ` +
    `Run this again before ${check.until}.`,
)
