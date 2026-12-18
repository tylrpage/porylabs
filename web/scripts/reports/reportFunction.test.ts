// @vitest-environment node
// POST /api/report (functions/api/report.ts; docs/replay-viewer.md, "Report (M6.3)") against an
// in-memory D1 from Miniflare with the real migrations: a report is stored as sent, one over
// the cap is refused, and a burst from one visitor is rate-limited.
import { readdirSync, readFileSync } from 'node:fs'
import { convertV4MiniflareOptions, Miniflare } from 'miniflare'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import {
  MAX_REPORT_BYTES,
  handleReport,
  RATE_LIMIT,
  RATE_WINDOW_MS,
  type D1Database,
} from '../../functions/api/report.ts'

const migrations = new URL('../../migrations/', import.meta.url)

let mf: Miniflare
/** Miniflare's D1 (the test's queries); the function sees it as its own D1Database. */
let db: Awaited<ReturnType<Miniflare['getD1Database']>>

beforeEach(async () => {
  mf = new Miniflare(
    convertV4MiniflareOptions({
      modules: true,
      script: 'export default {}',
      d1Databases: ['REPORTS'],
    }),
  )
  db = await mf.getD1Database('REPORTS')
  for (const file of readdirSync(migrations).sort()) {
    const sql = readFileSync(new URL(file, migrations), 'utf8')
    // D1's exec runs one statement per line; the migrations' statements span lines.
    for (const statement of sql
      .replace(/--.*$/gm, '')
      .split(';')
      .map((s) => s.trim())
      .filter(Boolean)) {
      await db.prepare(statement).run()
    }
  }
})

afterEach(async () => {
  await mf.dispose()
})

const report = (text = 'Riolu was in the deck') =>
  JSON.stringify({ format: 'porytools-report', version: 3, kind: 'bug', text })

function post(body: string, ip = '203.0.113.7', now = Date.now()) {
  const request = new Request('https://porytools.com/api/report', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'CF-Connecting-IP': ip },
    body,
  })
  return handleReport({ request, env: { REPORTS: db as unknown as D1Database } }, now)
}

const stored = async () =>
  (await db.prepare('SELECT id, received, report FROM reports ORDER BY id').all()).results as {
    id: number
    received: string
    report: string
  }[]

describe('POST /api/report', () => {
  it('stores the report exactly as sent, with when it came in', async () => {
    const body = report()
    const now = Date.parse('2026-12-18T10:00:00Z')
    const response = await post(body, undefined, now)
    expect(response.status).toBe(201)
    expect(await response.json()).toEqual({ id: 1 })
    expect(await stored()).toEqual([{ id: 1, received: '2026-12-18T10:00:00.000Z', report: body }])
  })

  it('keeps no visitor with the report, and forgets a send after the window', async () => {
    const now = Date.now()
    await post(report(), '203.0.113.7', now)
    const sends = (await db.prepare('SELECT visitor FROM sends').all()).results as {
      visitor: string
    }[]
    expect(sends).toHaveLength(1)
    expect(sends[0].visitor).not.toContain('203.0.113.7')
    await post(report(), '198.51.100.1', now + RATE_WINDOW_MS + 1)
    expect((await db.prepare('SELECT visitor FROM sends').all()).results).toHaveLength(1)
  })

  it('refuses a report over the cap, and stores nothing', async () => {
    const big = report('x'.repeat(MAX_REPORT_BYTES))
    const response = await post(big)
    expect(response.status).toBe(413)
    expect(await stored()).toEqual([])
  })

  it('counts the cap in bytes, not characters', async () => {
    const twoBytes = 'é'.repeat(MAX_REPORT_BYTES / 2)
    expect((await post(report(twoBytes))).status).toBe(413)
  })

  it('refuses what is not a report', async () => {
    expect((await post('not json')).status).toBe(400)
    expect((await post('{"format":"something-else"}')).status).toBe(400)
    expect(await stored()).toEqual([])
  })

  it('rate-limits a burst from one visitor, not others', async () => {
    const now = Date.now()
    for (let i = 0; i < RATE_LIMIT; i++) {
      expect((await post(report(`report ${i}`), '203.0.113.7', now + i)).status).toBe(201)
    }
    const refused = await post(report('one too many'), '203.0.113.7', now + RATE_LIMIT)
    expect(refused.status).toBe(429)
    expect(refused.headers.get('Retry-After')).toBe(String(RATE_WINDOW_MS / 1000))
    expect((await post(report('someone else'), '198.51.100.1', now + RATE_LIMIT)).status).toBe(201)
    expect((await stored()).map((r) => JSON.parse(r.report).text)).not.toContain('one too many')
    // After the window, the first visitor can send again.
    expect((await post(report('later'), '203.0.113.7', now + RATE_WINDOW_MS + 10)).status).toBe(201)
  })
})
