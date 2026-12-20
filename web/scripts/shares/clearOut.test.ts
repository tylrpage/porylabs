// @vitest-environment node
// `npm run clear-shares` (scripts/shares/clearOut.ts): the cutoff N months before today, and
// the script against a local copy of the shares database (wrangler's local D1 in a temporary
// folder, with the real migrations).
import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { clearOut, cutoff } from './clearOut.ts'

describe('cutoff', () => {
  it('is the same day N months before', () => {
    expect(cutoff('2026-12-20', 12)).toBe('2025-12-20')
    expect(cutoff('2026-12-20', 1)).toBe('2026-11-20')
    expect(cutoff('2026-12-20', 6)).toBe('2026-06-20')
  })

  it('crosses year boundaries', () => {
    expect(cutoff('2027-01-15', 1)).toBe('2026-12-15')
    expect(cutoff('2027-02-10', 14)).toBe('2025-12-10')
    expect(cutoff('2027-03-01', 27)).toBe('2024-12-01')
    expect(cutoff('2026-12-31', 0)).toBe('2026-12-31')
  })

  it('takes the month end when that month is shorter', () => {
    expect(cutoff('2026-03-31', 1)).toBe('2026-02-28')
    expect(cutoff('2024-03-31', 1)).toBe('2024-02-29')
    expect(cutoff('2026-05-31', 1)).toBe('2026-04-30')
    expect(cutoff('2027-12-31', 10)).toBe('2027-02-28')
    expect(cutoff('2026-03-30', 13)).toBe('2025-02-28')
    expect(cutoff('2026-07-31', 12)).toBe('2025-07-31')
  })

  it('keeps a month end that the earlier month has too', () => {
    expect(cutoff('2026-02-28', 1)).toBe('2026-01-28')
    expect(cutoff('2026-04-30', 1)).toBe('2026-03-30')
  })

  it('refuses a month count that is not a whole number of at least 0', () => {
    expect(() => cutoff('2026-12-20', -1)).toThrow()
    expect(() => cutoff('2026-12-20', 1.5)).toThrow()
    expect(() => cutoff('2026-12-20', Number.NaN)).toThrow()
  })
})

const WEB = fileURLToPath(new URL('../../', import.meta.url))
let db: string
const wrangler = (...args: string[]) =>
  execFileSync(
    process.execPath,
    [join(WEB, 'node_modules/wrangler/bin/wrangler.js'), ...args, '--local', '--persist-to', db],
    { cwd: WEB, encoding: 'utf8', env: { ...process.env, CI: '1' }, stdio: 'pipe' },
  )
const sql = (command: string) => wrangler('d1', 'execute', 'porylabs-shares', '--command', command)
const ids = () => {
  const out = wrangler(
    'd1',
    'execute',
    'porylabs-shares',
    '--json',
    '--command',
    'SELECT id FROM shares ORDER BY id',
  )
  const [first] = JSON.parse(out.slice(out.indexOf('['))) as { results: { id: string }[] }[]
  return first.results.map((r) => r.id)
}

beforeAll(() => {
  db = mkdtempSync(join(tmpdir(), 'porylabs-shares-db-'))
  wrangler('d1', 'migrations', 'apply', 'porylabs-shares')
  const link = (id: string, lastOpened: string) =>
    `('${id}', 'Replay ${id}', X'1f8b', 'hash', '2024-01-01', '${lastOpened}')`
  sql(
    'INSERT INTO shares (id, name, file, token_hash, created, last_opened) VALUES ' +
      [
        link('aaaaaaaaaaa', '2024-06-30'),
        link('bbbbbbbbbbb', '2025-12-19'),
        link('ccccccccccc', '2025-12-20'),
        link('ddddddddddd', '2026-12-01'),
      ].join(', '),
  )
}, 60000)

afterAll(() => rmSync(db, { recursive: true, force: true }))

describe('npm run clear-shares', () => {
  const source = () => ({ local: true, persistTo: db })

  it('shows the count first and deletes nothing without a yes', async () => {
    for (const answer of ['', 'no', 'n', 'nope', 'y es']) {
      const asked: string[] = []
      const result = await clearOut(source(), 12, '2026-12-20', async (question) => {
        asked.push(question)
        return answer
      })
      expect(asked).toEqual([
        'Delete 2 share links last opened before 2025-12-20? Type yes to delete: ',
      ])
      expect(result).toEqual({ cutoff: '2025-12-20', count: 2, deleted: false })
      expect(ids()).toEqual(['aaaaaaaaaaa', 'bbbbbbbbbbb', 'ccccccccccc', 'ddddddddddd'])
    }
  }, 120000)

  it('asks nothing when no link is that old', async () => {
    let asked = false
    const result = await clearOut(source(), 36, '2026-12-20', async () => {
      asked = true
      return 'yes'
    })
    expect(asked).toBe(false)
    expect(result).toEqual({ cutoff: '2023-12-20', count: 0, deleted: false })
    expect(ids()).toHaveLength(4)
  }, 60000)

  it('with a yes, deletes only links last opened before the cutoff', async () => {
    const result = await clearOut(source(), 12, '2026-12-20', async () => 'yes')
    expect(result).toEqual({ cutoff: '2025-12-20', count: 2, deleted: true })
    expect(ids()).toEqual(['ccccccccccc', 'ddddddddddd'])
  }, 60000)
})
