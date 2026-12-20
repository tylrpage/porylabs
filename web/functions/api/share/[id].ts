// GET and DELETE /api/share/<id>: open a share link, or stop it with its token
// (docs/replay-viewer.md, "Share links (M6.5)", "The server"). Nothing is cached at the edge,
// so a stopped link is gone at once.

import { json, sha256Hex } from '../../_lib/server.ts'
import { dayOf, type Env } from './index.ts'

type Context = { request: Request; env: Env; params: { id?: string | string[] } }

const idOf = (params: Context['params']) => (typeof params.id === 'string' ? params.id : '')

/** One answer for a missing link and a wrong token alike. */
const notFound = () => json(404, { error: 'notFound' }, { 'Cache-Control': 'no-store' })

/** GET: the Replay file gzipped, as it was sent; last opened becomes today (written only
 *  when the day changes). Clock passed in for tests. */
export async function handleOpen({ env, params }: Context, now: number): Promise<Response> {
  const db = env.SHARES
  const id = idOf(params)
  const row = await db
    .prepare('SELECT file, last_opened FROM shares WHERE id = ?')
    .bind(id)
    .first<{ file: ArrayBuffer | number[]; last_opened: string }>()
  if (!row) return notFound()
  const today = dayOf(now)
  if (row.last_opened !== today) {
    await db.prepare('UPDATE shares SET last_opened = ? WHERE id = ?').bind(today, id).run()
  }
  return new Response(new Uint8Array(row.file), {
    headers: { 'Content-Type': 'application/gzip', 'Cache-Control': 'no-store' },
  })
}

/** DELETE with `Authorization: Bearer <token>`: 204, or 404 for a wrong token or no such
 *  link alike. */
export async function handleStop({ request, env, params }: Context): Promise<Response> {
  const token = /^Bearer (.+)$/.exec(request.headers.get('Authorization') ?? '')?.[1]
  if (!token) return notFound()
  const result = await env.SHARES.prepare('DELETE FROM shares WHERE id = ? AND token_hash = ?')
    .bind(idOf(params), await sha256Hex(token))
    .run()
  if (result.meta.changes === 0) return notFound()
  return new Response(null, { status: 204, headers: { 'Cache-Control': 'no-store' } })
}

export const onRequestGet = (context: Context) => handleOpen(context, Date.now())
export const onRequestDelete = (context: Context) => handleStop(context)
