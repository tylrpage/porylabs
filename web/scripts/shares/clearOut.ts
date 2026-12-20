// Clears out share links not opened for a long time (docs/replay-viewer.md, "Share links
// (M6.5)", "The server"): given N months, it counts the links last opened before the cutoff,
// asks, and deletes them only on "yes". Run by hand; nothing runs on a schedule.
import { execFileSync } from 'node:child_process'
import { join } from 'node:path'
import { createInterface } from 'node:readline/promises'
import { fileURLToPath } from 'node:url'

/** Where wrangler reads the database: the live one, or a local copy. */
export interface Source {
  local: boolean
  /** The local copy's folder (wrangler's --persist-to); wrangler's own default when unset. */
  persistTo?: string
}

const WEB = fileURLToPath(new URL('../../', import.meta.url))
const WRANGLER = join(WEB, 'node_modules/wrangler/bin/wrangler.js')

const DAY = /^(\d{4})-(\d{2})-(\d{2})$/

/** The day `months` months before `today` (both `YYYY-MM-DD`): the same day of the month, or
 *  that month's last day when it is shorter (March 31 less one month is February 28 or 29). */
export function cutoff(today: string, months: number): string {
  if (!Number.isInteger(months) || months < 0) {
    throw new Error(`The number of months must be a whole number of at least 0, not ${months}`)
  }
  const m = DAY.exec(today)
  if (!m) throw new Error(`Not a day (YYYY-MM-DD): ${today}`)
  const index = Number(m[1]) * 12 + (Number(m[2]) - 1) - months
  const year = Math.floor(index / 12)
  const month = index - year * 12
  const lastDay = new Date(Date.UTC(year, month + 1, 0)).getUTCDate()
  const day = Math.min(Number(m[3]), lastDay)
  return `${String(year).padStart(4, '0')}-${String(month + 1).padStart(2, '0')}-${String(day).padStart(2, '0')}`
}

function execute<Row>(source: Source, command: string): Row[] {
  const args = [
    WRANGLER,
    'd1',
    'execute',
    'porylabs-shares',
    source.local ? '--local' : '--remote',
    ...(source.persistTo ? ['--persist-to', source.persistTo] : []),
    '--json',
    '--command',
    command,
  ]
  const out = execFileSync(process.execPath, args, {
    cwd: WEB,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  const [first] = JSON.parse(out.slice(out.indexOf('['))) as { results: Row[] }[]
  return first.results
}

export interface ClearOut {
  cutoff: string
  /** Links last opened before the cutoff, counted before asking. */
  count: number
  deleted: boolean
}

/** Counts the links last opened before the cutoff, asks (only when there are some), and
 *  deletes them when the answer is "yes" (any case, around spaces); any other answer deletes
 *  nothing. */
export async function clearOut(
  source: Source,
  months: number,
  today: string,
  ask: (question: string) => Promise<string>,
): Promise<ClearOut> {
  const before = cutoff(today, months)
  const [{ count }] = execute<{ count: number }>(
    source,
    `SELECT COUNT(*) AS count FROM shares WHERE last_opened < '${before}'`,
  )
  if (count === 0) return { cutoff: before, count, deleted: false }
  const answer = await ask(
    `Delete ${count} share link${count === 1 ? '' : 's'} last opened before ${before}? Type yes to delete: `,
  )
  if (answer.trim().toLowerCase() !== 'yes') return { cutoff: before, count, deleted: false }
  execute(source, `DELETE FROM shares WHERE last_opened < '${before}'`)
  return { cutoff: before, count, deleted: true }
}

const USAGE = 'Usage: npm run clear-shares -- <months> [--local [--persist-to <dir>]]'

async function main() {
  const args = process.argv.slice(2)
  const value = (flag: string) => {
    const i = args.indexOf(flag)
    return i < 0 ? undefined : args[i + 1]
  }
  const months = Number(args[0])
  if (args.length === 0 || !Number.isInteger(months) || months < 1) {
    console.error(USAGE)
    process.exitCode = 1
    return
  }
  const source = { local: args.includes('--local'), persistTo: value('--persist-to') }
  const today = new Date().toISOString().slice(0, 10)
  const where = source.local ? 'the local copy' : 'porylabs-shares (remote)'
  console.log(`Share links in ${where} last opened before ${cutoff(today, months)}:`)
  const rl = createInterface({ input: process.stdin, output: process.stdout })
  try {
    const result = await clearOut(source, months, today, (q) => rl.question(q))
    console.log(
      result.count === 0
        ? 'None. Nothing deleted.'
        : result.deleted
          ? `Deleted ${result.count}.`
          : 'Nothing deleted.',
    )
  } finally {
    rl.close()
  }
}

if (import.meta.main) await main()
