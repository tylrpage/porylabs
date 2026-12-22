// Asks the forward search and the site's solver the same questions in the browser's build (the
// WASM, a thread a question) and says who is ahead, level or behind, with the odds and the times.
// It builds what is stale first. Questions: the hard goals, "X is Active" goals and a sample of
// the wide run (`solver/tests/common/questions.rs`), and the test lines that run
// (docs/test-lines.md). The table goes to solver/target/both-solvers.md.
//
//   npm run both-solvers -- [--quick] [--thinning none|noSearches|all] [--seconds 20]
//     [--site-seconds 60] [--every 4] [--only <text>] [--threads 8]
//
// --quick: two questions, 20 s each for either solver. --thinning: the site's solver's (none by default: the forward search
// doesn't thin). --seconds: a question's time for the forward search; --site-seconds: for the
// site's solver, which has no odds until it is done. --every: every how many of the wide run's
// nodes (0: none). --only: the questions whose label contains it.
import { execFileSync, spawn } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { Worker } from 'node:worker_threads'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import { analysisCards } from '../../src/game/analysis.ts'
import type { GameRecord } from '../../src/game/solver.ts'
import type { Thinning } from '../../src/game/types/Thinning'
import type { Job, Solver } from './ask.ts'
import { said, summary, table, verdict, type Answer, type Question, type Row } from './compare.ts'

const web = path.resolve(import.meta.dirname, '..', '..')
const solver = path.resolve(web, '..', 'solver')
const out = path.join(solver, 'target')

const { values: given } = parseArgs({
  options: {
    quick: { type: 'boolean', default: false },
    thinning: { type: 'string', default: 'none' },
    seconds: { type: 'string', default: '20' },
    'site-seconds': { type: 'string' },
    every: { type: 'string', default: '4' },
    only: { type: 'string', default: '' },
    threads: { type: 'string', default: '8' },
  },
})
const args = { ...given, 'site-seconds': given['site-seconds'] ?? (given.quick ? '20' : '60') }
function number(name: 'seconds' | 'site-seconds' | 'every' | 'threads', least: number): number {
  const n = Number(args[name])
  if (!(n >= least)) throw new Error(`--${name}: a number, ${least} or more`)
  return n
}
const seconds = number('seconds', 0)
const siteSeconds = number('site-seconds', 0)
const every = args.quick ? 0 : number('every', 0)
const threads = number('threads', 1)
if (!['none', 'noSearches', 'all'].includes(args.thinning))
  throw new Error('--thinning: none, noSearches or all')
const thinning = args.thinning as Thinning

const readJson = (file: string): unknown => JSON.parse(readFileSync(file, 'utf8'))

/** The questions but the test lines, written by the Rust tests, which import the games. */
function writeQuestions(): Promise<Question[]> {
  mkdirSync(out, { recursive: true })
  const file = path.join(out, 'both-solvers-questions.json')
  const cargo = path.join(os.homedir(), '.cargo', 'bin')
  const env = {
    ...process.env,
    PATH: `${cargo}${path.delimiter}${process.env.PATH}`,
    QUESTIONS: file,
    EVERY: String(every),
  }
  const test = ['test', '--quiet', '--test', 'both_solvers', '--', '--ignored']
  return new Promise((done, failed) => {
    let said = ''
    const run = spawn('cargo', test, { cwd: solver, env })
    run.stdout.on('data', (text) => (said += text))
    run.stderr.on('data', (text) => (said += text))
    run.on('error', failed)
    run.on('close', (code) =>
      code === 0
        ? done(readJson(file) as Question[])
        : failed(new Error(`The questions weren't written:\n${said}`)),
    )
  })
}

/** One solver's answer, in a thread of its own, stopped `limit` seconds after it starts. */
function answer(job: Job, limit: number): Promise<Answer> {
  return new Promise((done) => {
    const worker = new Worker(new URL('./worker.ts', import.meta.url), { workerData: job })
    let timer: NodeJS.Timeout | undefined
    const end = (a: Answer) => {
      clearTimeout(timer)
      done(a)
      void worker.terminate()
    }
    worker.on('message', (m: 'started' | Answer) => {
      if (m !== 'started') return end(m)
      timer = setTimeout(() => end({ why: `none in ${limit} s`, seconds: limit }), limit * 1000)
    })
    worker.on('error', (e) => end({ why: `failed: ${String(e)}`, seconds: 0 }))
    worker.on('exit', () => end({ why: 'failed: its thread stopped', seconds: 0 }))
  })
}

const since = performance.now()
const minutes = () => `${((performance.now() - since) / 60_000).toFixed(1)} min`

// Written while the WASM builds: the two don't share a build.
const writing = writeQuestions()
writing.catch(() => {})
execFileSync(process.execPath, ['scripts/wasm/build-wasm.ts', '--if-stale'], {
  cwd: web,
  stdio: 'inherit',
})
const lines = readJson(path.join(solver, 'tests/fixtures/test-lines.json')) as Question[]
let questions = [...lines, ...(await writing)]
if (args.quick)
  questions = ['test line: ', 'active: '].map((kind) =>
    questions.find((q) => q.label.startsWith(kind))!,
  )
questions = questions.filter((q) => q.label.includes(args.only))
if (!questions.length) throw new Error(`No question has "${args.only}" in its label`)
console.log(`${questions.length} questions, ready after ${minutes()}`)

const db = new CardDb(readJson(path.join(web, 'public/data/cards.json')) as CardData)
const cards = new Map<string, string>()
const rows = questions.map((question) => ({ question }) as Row)
const asks = rows.flatMap((row) => (['forward', 'site'] as const).map((who) => ({ row, who })))
async function work(): Promise<void> {
  for (let next = asks.shift(); next; next = asks.shift()) {
    const { row, who }: { row: Row; who: Solver } = next
    const { question } = row
    const record = JSON.stringify(question.record)
    if (!cards.has(record)) cards.set(record, analysisCards(db, question.record as GameRecord))
    const job: Job = {
      solver: who,
      record,
      node: question.node ?? undefined,
      goal: JSON.stringify(question.goal),
      cards: cards.get(record)!,
      thinning,
      seconds,
    }
    // The forward search stops itself; the rest is for a search that doesn't get to.
    row[who] = await answer(job, who === 'site' ? siteSeconds : seconds + 30)
  }
}
await Promise.all(Array.from({ length: Math.min(threads, asks.length) }, work))

const setup =
  `Site's thinning: ${thinning}. The forward search had ${seconds} s a question, the site's ` +
  `solver ${siteSeconds} s, ${threads} at once.`
const file = path.join(out, 'both-solvers.md')
writeFileSync(file, `# Both solvers\n\n${setup}\n\n${summary(rows)}\n\n${table(rows)}\n`)
for (const r of rows)
  if (verdict(r) !== 'level')
    console.log(
      `${verdict(r)}: ${r.question.label}: ${said(r.forward)} in ${r.forward.seconds.toFixed(1)} s, ` +
        `the site's ${said(r.site)} in ${r.site.seconds.toFixed(1)} s`,
    )
console.log(`\n${setup}\n${summary(rows)}\n\nTook ${minutes()}. Every question: ${file}`)
