// @vitest-environment node
// The share server (functions/api/share/; docs/replay-viewer.md, "Share links (M6.5)", "The
// server") against an in-memory D1 from Miniflare with the real migrations: request in,
// response out, and the rows left.
import { createHash } from 'node:crypto'
import { gzipSync } from 'node:zlib'
import type { Miniflare } from 'miniflare'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { D1Database } from '../../functions/_lib/server.ts'
import {
  handleShare,
  MAX_SENT_BYTES,
  MAX_UNZIPPED_BYTES,
  RATE_LIMIT,
  RATE_WINDOW_MS,
} from '../../functions/api/share/index.ts'
import { handleOpen, handleStop } from '../../functions/api/share/[id].ts'
import { memoryD1, type MemoryD1 } from '../memoryD1.ts'

const migrations = new URL('../../migrations-shares/', import.meta.url)

let mf: Miniflare
let db: MemoryD1
/** Every SQL statement the functions ran, in order. */
let ran: string[]

beforeEach(async () => {
  ;({ mf, db } = await memoryD1('SHARES', migrations))
  ran = []
})

afterEach(async () => {
  await mf.dispose()
})

/** The D1 the functions see: Miniflare's, noting each statement they prepare. */
function env() {
  const real = db as unknown as D1Database
  const watched: D1Database = {
    prepare: (sql) => {
      ran.push(sql)
      return real.prepare(sql)
    },
    batch: (statements) => real.batch(statements),
  }
  return { SHARES: watched }
}

const replayFile = (name = 'Dragapult vs Gardevoir', notes = ['Should have benched Duskull']) =>
  JSON.stringify({ format: 'porylabs-replay', version: 2, name, record: {}, notes, goals: [] })

const gz = (text: string) => new Uint8Array(gzipSync(Buffer.from(text, 'utf8')))

const DAY1 = Date.parse('2026-12-20T09:00:00Z')
const DAY1_LATER = Date.parse('2026-12-20T23:30:00Z')
const DAY2 = Date.parse('2026-12-21T00:10:00Z')

function post(body: Uint8Array, ip = '203.0.113.7', now = DAY1) {
  const request = new Request('https://porylabs.com/api/share', {
    method: 'POST',
    headers: { 'Content-Type': 'application/gzip', 'CF-Connecting-IP': ip },
    body,
  })
  return handleShare({ request, env: env() }, now)
}

function get(id: string, now = DAY1) {
  const request = new Request(`https://porylabs.com/api/share/${id}`)
  return handleOpen({ request, env: env(), params: { id } }, now)
}

function del(id: string, token: string | null) {
  const request = new Request(`https://porylabs.com/api/share/${id}`, {
    method: 'DELETE',
    headers: token === null ? {} : { Authorization: `Bearer ${token}` },
  })
  return handleStop({ request, env: env(), params: { id } })
}

async function share(text = replayFile(), now = DAY1, ip = '203.0.113.7') {
  const response = await post(gz(text), ip, now)
  expect(response.status).toBe(201)
  return (await response.json()) as { id: string; token: string }
}

type Row = {
  id: string
  name: string
  file: unknown
  token_hash: string
  created: string
  last_opened: string
}
const rows = async () => (await db.prepare('SELECT * FROM shares').all()).results as Row[]

describe('POST /api/share', () => {
  it('stores the Replay file and returns an unguessable id and a token', async () => {
    const { id, token } = await share()
    expect(id).toMatch(/^[0-9A-Za-z]{11}$/)
    expect(token).toMatch(/^[0-9A-Za-z]{22,}$/)
    const [row] = await rows()
    expect(row).toMatchObject({
      id,
      name: 'Dragapult vs Gardevoir',
      created: '2026-12-20',
      last_opened: '2026-12-20',
    })
    const other = await share(replayFile('Another'), DAY1, '198.51.100.1')
    expect(other.id).not.toBe(id)
    expect(other.token).not.toBe(token)
  })

  it('stores the token’s SHA-256, never the token', async () => {
    const { token } = await share()
    const [row] = await rows()
    const expected = createHash('sha256').update(token).digest('hex')
    expect(row.token_hash).toBe(expected)
    const everything = JSON.stringify(await rows())
    expect(everything).not.toContain(token)
  })

  it('refuses a body over the cap as sent, and stores nothing', async () => {
    const big = new Uint8Array(MAX_SENT_BYTES + 1)
    expect((await post(big)).status).toBe(413)
    expect(await rows()).toEqual([])
  })

  it('refuses a body whose unzipped size is over the cap', async () => {
    // Zeros compress to almost nothing: small as sent, over the cap unzipped.
    const bomb = replayFile('Bomb', ['0'.repeat(MAX_UNZIPPED_BYTES)])
    const body = gz(bomb)
    expect(body.byteLength).toBeLessThan(MAX_SENT_BYTES)
    expect((await post(body)).status).toBe(413)
    expect(await rows()).toEqual([])
  })

  it('refuses anything but a porylabs Replay file', async () => {
    expect((await post(gz('not json'))).status).toBe(400)
    expect((await post(gz('{"format":"porylabs-report"}'))).status).toBe(400)
    expect((await post(new TextEncoder().encode(replayFile()))).status).toBe(400)
    expect(await rows()).toEqual([])
  })

  it('rate-limits a burst from one visitor, not others', async () => {
    for (let i = 0; i < RATE_LIMIT; i++) {
      expect((await post(gz(replayFile(`Game ${i}`)), '203.0.113.7', DAY1 + i)).status).toBe(201)
    }
    const refused = await post(gz(replayFile('One too many')), '203.0.113.7', DAY1 + RATE_LIMIT)
    expect(refused.status).toBe(429)
    expect(refused.headers.get('Retry-After')).toBe(String(RATE_WINDOW_MS / 1000))
    expect((await post(gz(replayFile('Someone else')), '198.51.100.1', DAY1)).status).toBe(201)
    expect((await rows()).map((r) => r.name)).not.toContain('One too many')
    const later = await post(gz(replayFile('Later')), '203.0.113.7', DAY1 + RATE_WINDOW_MS + 10)
    expect(later.status).toBe(201)
    const sends = (await db.prepare('SELECT visitor FROM sends').all()).results as {
      visitor: string
    }[]
    expect(JSON.stringify(sends)).not.toContain('203.0.113.7')
  })
})

describe('GET /api/share/<id>', () => {
  it('returns the same bytes as sent, uncached', async () => {
    const sent = gz(replayFile())
    const response = await post(sent)
    const { id } = (await response.json()) as { id: string }
    const opened = await get(id)
    expect(opened.status).toBe(200)
    expect(opened.headers.get('Cache-Control')).toBe('no-store')
    expect(new Uint8Array(await opened.arrayBuffer())).toEqual(sent)
  })

  it('is 404 for an unknown id', async () => {
    expect((await get('AAAAAAAAAAA')).status).toBe(404)
  })

  it('sets last opened to today, writing only when the day changes', async () => {
    const { id } = await share(replayFile(), DAY1)
    ran = []
    await get(id, DAY1_LATER)
    expect(ran.filter((sql) => sql.startsWith('UPDATE'))).toEqual([])
    expect((await rows())[0].last_opened).toBe('2026-12-20')
    await get(id, DAY2)
    expect(ran.filter((sql) => sql.startsWith('UPDATE'))).toHaveLength(1)
    expect((await rows())[0].last_opened).toBe('2026-12-21')
    expect((await rows())[0].created).toBe('2026-12-20')
  })
})

describe('DELETE /api/share/<id>', () => {
  it('removes the link with its token', async () => {
    const { id, token } = await share()
    expect((await del(id, token)).status).toBe(204)
    expect(await rows()).toEqual([])
    expect((await get(id)).status).toBe(404)
  })

  it('answers a wrong token as a missing link, and removes nothing', async () => {
    const { id, token } = await share()
    const other = await share(replayFile('Other'), DAY1, '198.51.100.1')
    const wrong = await del(id, other.token)
    const none = await del(id, null)
    const missing = await del('AAAAAAAAAAA', token)
    for (const response of [wrong, none, missing]) {
      expect(response.status).toBe(404)
    }
    const bodies = await Promise.all([wrong, none, missing].map((r) => r.text()))
    expect(new Set(bodies).size).toBe(1)
    expect(await rows()).toHaveLength(2)
    expect((await get(id)).status).toBe(200)
  })
})
