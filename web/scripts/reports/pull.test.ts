// @vitest-environment node
// `npm run reports` (scripts/reports/pull.ts) against a local dev database: wrangler's local
// D1 in a temporary folder, with the real migrations. It writes each new report as sent, and
// a second pull brings only what came in since.
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { pullReports } from './pull.ts'

const WEB = fileURLToPath(new URL('../../', import.meta.url))
const wrangler = (...args: string[]) =>
  execFileSync(
    process.execPath,
    [join(WEB, 'node_modules/wrangler/bin/wrangler.js'), ...args, '--local', '--persist-to', db],
    { cwd: WEB, encoding: 'utf8', env: { ...process.env, CI: '1' }, stdio: 'pipe' },
  )

let db: string
let out: string
const report = (text: string) =>
  JSON.stringify({ format: 'porytools-report', version: 3, kind: 'bug', text }, null, 2)
const insert = (received: string, body: string) =>
  wrangler(
    'd1',
    'execute',
    'porytools-reports',
    '--command',
    `INSERT INTO reports (received, report) VALUES ('${received}', '${body.replaceAll("'", "''")}')`,
  )

beforeAll(() => {
  db = mkdtempSync(join(tmpdir(), 'porytools-reports-db-'))
  out = mkdtempSync(join(tmpdir(), 'porytools-reports-out-'))
  wrangler('d1', 'migrations', 'apply', 'porytools-reports')
}, 60000)

afterAll(() => {
  rmSync(db, { recursive: true, force: true })
  rmSync(out, { recursive: true, force: true })
})

describe('npm run reports', () => {
  it('pulls each new report into a file, as sent, and only new ones after that', () => {
    const first = report("Riolu's line is missing")
    insert('2026-12-18T10:00:00.000Z', first)
    expect(pullReports({ local: true, persistTo: db }, out)).toEqual(['report-1-2026-12-18.json'])
    expect(readFileSync(join(out, 'report-1-2026-12-18.json'), 'utf8')).toBe(first)

    const second = report('Another one')
    insert('2026-12-19T08:00:00.000Z', second)
    expect(pullReports({ local: true, persistTo: db }, out)).toEqual(['report-2-2026-12-19.json'])
    expect(readdirSync(out).sort()).toEqual([
      'report-1-2026-12-18.json',
      'report-2-2026-12-19.json',
    ])
    expect(pullReports({ local: true, persistTo: db }, out)).toEqual([])
  }, 60000)
})
