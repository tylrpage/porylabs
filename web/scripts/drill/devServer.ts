// Decklist drilling on the dev server (vite.config.ts): the live site's own functions, over an in-memory
// database filled by the live site's own upload from the files last written on this computer. A file
// written again is read again. Also hands /dev/decklist-drilling its file whole.

import { createReadStream, existsSync, readFileSync, statSync } from 'node:fs'
import type { IncomingMessage, ServerResponse } from 'node:http'
import type { Miniflare } from 'miniflare'
import type { DrillEnv } from '../../functions/_lib/drill.ts'
import { handleDaily } from '../../functions/api/drill/daily.ts'
import { handleEndless } from '../../functions/api/drill/endless.ts'
import type { DailyFile } from '../../src/drill/daily.ts'
import { memoryD1 } from '../memoryD1.ts'
import { DAILIES_FILE, SET_FILE } from './files.ts'
import type { DrillSet } from './set.ts'
import { uploadStatements } from './upload.ts'

const writtenAt = () =>
  [DAILIES_FILE, SET_FILE].map((f) => (existsSync(f) ? statSync(f).mtimeMs : 0)).join()

let filled: { from: string; mf: Miniflare; env: DrillEnv } | undefined

async function fill(from: string) {
  await filled?.mf.dispose()
  filled = undefined
  const { mf, db } = await memoryD1('DRILLS', new URL('../../migrations-drills/', import.meta.url))
  const { dailies } = JSON.parse(readFileSync(DAILIES_FILE, 'utf8')) as DailyFile
  const statements = uploadStatements({
    id: Date.now(),
    set: JSON.parse(readFileSync(SET_FILE, 'utf8')) as DrillSet,
    dailies: dailies.map((daily) => ({ daily, lessons: [] })),
  })
  // One call for them all: `exec` takes a statement a line, and JSON has no line breaks of its own.
  await db.exec(statements.join('\n'))
  filled = { from, mf, env: { DRILLS: db as unknown as DrillEnv['DRILLS'] } }
  return filled.env
}

let filling: Promise<unknown> = Promise.resolve()

/** The database, filled again when a file has changed: one request at a time looks. */
function envNow(): Promise<DrillEnv> {
  const env = filling
    .catch(() => {})
    .then(() => {
      const from = writtenAt()
      return filled?.from === from ? filled.env : fill(from)
    })
  filling = env
  return env
}

async function bodyOf(req: IncomingMessage): Promise<Uint8Array<ArrayBuffer>> {
  const chunks: Buffer[] = []
  for await (const chunk of req) chunks.push(chunk as Buffer)
  return new Uint8Array(Buffer.concat(chunks))
}

export async function answer(req: IncomingMessage, res: ServerResponse): Promise<void> {
  const url = new URL(req.url!, 'http://localhost')
  if (url.pathname === '/dev-data/dailies.json' && existsSync(DAILIES_FILE)) {
    res.setHeader('Content-Type', 'application/json')
    createReadStream(DAILIES_FILE).pipe(res)
    return
  }
  let response = new Response(null, { status: 404 })
  if (url.pathname.startsWith('/api/drill/')) {
    if (!existsSync(DAILIES_FILE) || !existsSync(SET_FILE))
      throw new Error('No questions yet. Run: npm run drill-dailies, and npm run drill-set')
    const env = await envNow()
    if (url.pathname === '/api/drill/daily' && req.method === 'GET')
      response = await handleDaily({ request: new Request(url), env }, Date.now())
    if (url.pathname === '/api/drill/endless' && req.method === 'POST') {
      const request = new Request(url, { method: 'POST', body: await bodyOf(req) })
      response = await handleEndless({ request, env }, Date.now(), Math.random)
    }
  }
  res.statusCode = response.status
  response.headers.forEach((value, name) => res.setHeader(name, value))
  res.end(await response.text())
}
