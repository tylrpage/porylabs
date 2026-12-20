// /s/<id>: the app's page, with Open Graph tags naming the link's Replay so Discord and others
// show a preview (docs/replay-viewer.md, "Share links (M6.5)", "The server"). The app then
// opens the link itself, as on any other path. An unknown id, or a database that doesn't
// answer, gets the plain page, which shows the link's error as usual. A preview reads only the
// name: it doesn't count as an opening.

import type { D1Database } from '../_lib/server.ts'

interface Env {
  SHARES: D1Database
  /** Pages' static assets. */
  ASSETS: { fetch(input: Request | string | URL): Promise<Response> }
}

type Context = { request: Request; env: Env; params: { id?: string | string[] } }

export const PREVIEW_DESCRIPTION = 'A Pokémon TCG Replay on porylabs'
/** The title for a Replay stored without a name. */
const UNNAMED = 'Shared Replay'

const ESCAPES: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
}
const escapeHtml = (text: string) => text.replace(/[&<>"']/g, (c) => ESCAPES[c])

async function nameOf(db: D1Database, id: string): Promise<string | null> {
  try {
    const row = await db
      .prepare('SELECT name FROM shares WHERE id = ?')
      .bind(id)
      .first<{ name: string | null }>()
    return row ? row.name || UNNAMED : null
  } catch {
    return null
  }
}

export async function handlePreview({ request, env, params }: Context): Promise<Response> {
  const id = typeof params.id === 'string' ? params.id : ''
  const [page, name] = await Promise.all([
    env.ASSETS.fetch(new URL('/', request.url)),
    nameOf(env.SHARES, id),
  ])
  if (name === null || !page.ok) return page
  const html = await page.text()
  const tags =
    `  <meta property="og:title" content="${escapeHtml(name)}" />\n` +
    `    <meta property="og:description" content="${escapeHtml(PREVIEW_DESCRIPTION)}" />\n` +
    `    <meta property="og:type" content="website" />\n  `
  const at = html.indexOf('</head>')
  if (at < 0) return new Response(html, page)
  const headers = new Headers(page.headers)
  headers.delete('ETag')
  headers.delete('Content-Length')
  headers.set('Cache-Control', 'no-store')
  return new Response(html.slice(0, at) + tags + html.slice(at), { status: 200, headers })
}

export const onRequestGet = (context: Context) => handlePreview(context)
