// @vitest-environment node
// Share link previews (functions/s/[id].ts; docs/replay-viewer.md, "Share links (M6.5)", "The
// server"): a request for /s/<id> with a faked app page and an in-memory D1 → the HTML served.
import type { Miniflare } from 'miniflare'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { D1Database } from '../../functions/_lib/server.ts'
import { handlePreview, PREVIEW_DESCRIPTION } from '../../functions/s/[id].ts'
import { memoryD1, type MemoryD1 } from '../memoryD1.ts'

const migrations = new URL('../../migrations-shares/', import.meta.url)

let mf: Miniflare
let db: MemoryD1
/** The paths the function asked the static assets for. */
let fetched: string[]

beforeEach(async () => {
  ;({ mf, db } = await memoryD1('SHARES', migrations))
  fetched = []
})

afterEach(async () => {
  await mf.dispose()
})

/** The built app page, as Pages serves it for any path without a file. */
const APP_PAGE = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <title>porylabs — Pokémon TCG deck analysis</title>
    <script type="module" crossorigin src="/assets/index-abc123.js"></script>
  </head>
  <body>
    <div id="root"></div>
  </body>
</html>
`

function env() {
  return {
    SHARES: db as unknown as D1Database,
    ASSETS: {
      fetch: (input: Request | string | URL) => {
        const url = new URL(input instanceof Request ? input.url : input)
        fetched.push(url.pathname)
        return Promise.resolve(
          new Response(APP_PAGE, {
            headers: { 'Content-Type': 'text/html; charset=utf-8', ETag: '"page"' },
          }),
        )
      },
    },
  }
}

async function store(id: string, name: string) {
  await db
    .prepare(
      'INSERT INTO shares (id, name, file, token_hash, created, last_opened) VALUES (?, ?, ?, ?, ?, ?)',
    )
    .bind(id, name, new Uint8Array([1, 2, 3]), 'hash', '2026-12-01', '2026-12-01')
    .run()
}

async function preview(id: string, query = '') {
  const request = new Request(`https://porylabs.com/s/${id}${query}`)
  const response = await handlePreview({ request, env: env(), params: { id } })
  return { response, html: await response.text() }
}

/** The content of the page's `<meta property="…">`, or null. */
function meta(html: string, property: string): string | null {
  const match = new RegExp(`<meta property="${property}" content="([^"]*)"`).exec(html)
  return match ? match[1] : null
}

describe('/s/<id>', () => {
  it("serves the app page with the Replay's name as og:title and the description", async () => {
    await store('AbCdEfGhIjK', 'Dragapult vs Gardevoir')
    const { response, html } = await preview('AbCdEfGhIjK', '?at=12')
    expect(response.status).toBe(200)
    expect(response.headers.get('Content-Type')).toBe('text/html; charset=utf-8')
    expect(meta(html, 'og:title')).toBe('Dragapult vs Gardevoir')
    expect(meta(html, 'og:description')).toBe('A Pokémon TCG Replay on porylabs')
    expect(PREVIEW_DESCRIPTION).toBe('A Pokémon TCG Replay on porylabs')
  })

  it('escapes a name holding <, ", & and \'', async () => {
    await store('AbCdEfGhIjK', `"Lost" & <script>alert('x')</script>`)
    const { html } = await preview('AbCdEfGhIjK')
    expect(meta(html, 'og:title')).toBe(
      '&quot;Lost&quot; &amp; &lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;',
    )
    expect(html).not.toContain('<script>alert')
  })

  it('serves the plain app page for an unknown id', async () => {
    const { response, html } = await preview('NoSuchLink1')
    expect(response.status).toBe(200)
    expect(html).toBe(APP_PAGE)
  })

  it('leaves the rest of the app page as it was, so the app still loads', async () => {
    await store('AbCdEfGhIjK', 'Dragapult vs Gardevoir')
    const { response, html } = await preview('AbCdEfGhIjK')
    expect(fetched).toEqual(['/'])
    const withoutPreview = html.replace(/\s*<meta property="og:[^>]*>/g, '')
    expect(withoutPreview).toBe(APP_PAGE)
    expect(html.indexOf('og:title')).toBeLessThan(html.indexOf('</head>'))
    // The page names the link's own Replay: never cached, so Stop sharing takes effect at once.
    expect(response.headers.get('Cache-Control')).toBe('no-store')
    expect(response.headers.get('ETag')).toBeNull()
  })

  it("doesn't count a preview as an opening", async () => {
    await store('AbCdEfGhIjK', 'Dragapult vs Gardevoir')
    await preview('AbCdEfGhIjK')
    const row = await db
      .prepare('SELECT last_opened FROM shares WHERE id = ?')
      .bind('AbCdEfGhIjK')
      .first<{ last_opened: string }>()
    expect(row?.last_opened).toBe('2026-12-01')
  })

  it('names a Replay with no name "Shared Replay"', async () => {
    await store('AbCdEfGhIjK', '')
    const { html } = await preview('AbCdEfGhIjK')
    expect(meta(html, 'og:title')).toBe('Shared Replay')
  })
})
