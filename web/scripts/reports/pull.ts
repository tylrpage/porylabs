// Pulls new reports from the reports database into local files the analysis-report skill
// reads (docs/replay-viewer.md, "Report (M6.3)"). "New" means an id above the highest already
// in the folder, so deleting a file doesn't pull it again.
import { execFileSync } from 'node:child_process'
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

export interface StoredReport {
  id: number
  received: string
  report: string
}

/** Where wrangler reads the database: the live one, or the local dev copy. */
export interface Source {
  local: boolean
  /** The local copy's folder (wrangler's --persist-to); wrangler's own default when unset. */
  persistTo?: string
}

const WEB = fileURLToPath(new URL('../../', import.meta.url))
const WRANGLER = join(WEB, 'node_modules/wrangler/bin/wrangler.js')
const PAGE = 20

/** A report's file name: its id, then the day it came in. */
export const reportFile = (r: StoredReport) => `report-${r.id}-${r.received.slice(0, 10)}.json`

/** The highest report id among the folder's files, 0 for none. */
export function lastPulled(dir: string): number {
  let last = 0
  for (const name of readdirSync(dir)) {
    const id = /^report-(\d+)-/.exec(name)?.[1]
    if (id) last = Math.max(last, Number(id))
  }
  return last
}

function query(source: Source, after: number): StoredReport[] {
  const args = [
    WRANGLER,
    'd1',
    'execute',
    'porytools-reports',
    source.local ? '--local' : '--remote',
    ...(source.persistTo ? ['--persist-to', source.persistTo] : []),
    '--json',
    '--command',
    `SELECT id, received, report FROM reports WHERE id > ${after} ORDER BY id LIMIT ${PAGE}`,
  ]
  const out = execFileSync(process.execPath, args, {
    cwd: WEB,
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  const [first] = JSON.parse(out.slice(out.indexOf('['))) as { results: StoredReport[] }[]
  return first.results
}

/** Writes every report after the folder's last into it; returns the files written. */
export function pullReports(source: Source, dir: string): string[] {
  mkdirSync(dir, { recursive: true })
  const written: string[] = []
  let after = lastPulled(dir)
  for (;;) {
    const page = query(source, after)
    for (const r of page) {
      const name = reportFile(r)
      writeFileSync(join(dir, name), r.report)
      written.push(name)
      after = r.id
    }
    if (page.length < PAGE) return written
  }
}

function main() {
  const args = process.argv.slice(2)
  const value = (flag: string) => {
    const i = args.indexOf(flag)
    return i < 0 ? undefined : args[i + 1]
  }
  const out = value('--out') ?? join(WEB, '..', 'reports')
  const written = pullReports(
    { local: args.includes('--local'), persistTo: value('--persist-to') },
    out,
  )
  console.log(
    written.length === 0
      ? `No new reports (folder: ${out})`
      : `${written.length} new report${written.length === 1 ? '' : 's'} in ${out}:\n` +
          written.map((n) => `  ${n}`).join('\n'),
  )
}

if (import.meta.main) main()
