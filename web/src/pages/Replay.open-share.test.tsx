// Opening a share link (docs/replay-viewer.md, "Share links (M6.5)", "Opening a link"): the
// link's copy is saved as a new Saved Replay under the sharer's name, or the Saved Replay that
// holds the link unedited opens; the address becomes /replay/<id>, at ?at's node. The network
// is faked: the server answers GET /api/share/<id> with the gzipped Replay file it was sent.
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import cardsJson from '../../public/data/cards.json?raw'
import {
  allSaved,
  currentAddress,
  fillStorage,
  finished,
  forgetSaved,
  goBack,
  openReplay,
  pickMenuItem,
  savedAt,
  seedReplay,
  shareDialog,
  turnOffStorage,
  writeNote,
} from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const gzip = (text: string) =>
  new Response(new Response(text).body!.pipeThrough(new CompressionStream('gzip'))).arrayBuffer()

/** The share server: links made by POST /api/share (or put here by a test), each answered
 *  by GET /api/share/<id> as the gzipped file it holds. `offline` makes every call fail. */
function stubServer() {
  const links = new Map<string, ArrayBuffer>()
  const server = { links, offline: false, gets: 0 }
  const data = fixtureFetch(cardsJson)
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      if (!url.startsWith('/api/share')) return data(url)
      if (server.offline) throw new TypeError('Failed to fetch')
      if (url === '/api/share' && init?.method === 'POST') {
        const id = `link${links.size + 1}abcde`.slice(0, 11)
        links.set(id, init.body as ArrayBuffer)
        return new Response(JSON.stringify({ id, token: `token-${id}` }), { status: 201 })
      }
      const id = url.slice('/api/share/'.length)
      server.gets++
      const body = links.get(id)
      if (!body) return new Response(JSON.stringify({ error: 'notFound' }), { status: 404 })
      return new Response(body, {
        status: 200,
        headers: { 'Content-Type': 'application/gzip', 'Cache-Control': 'no-store' },
      })
    }),
  )
  return server
}

/** A Replay file the sharer exported: the sample game, named, with a note at the start. */
const sharedFile = (name = 'Dragapult vs Gardevoir - Dec 1', version = 2) =>
  JSON.stringify({
    format: 'porylabs-replay',
    version,
    name,
    record: JSON.parse(liveGame),
    notes: [{ node: null, text: 'Look at turn 2' }],
    goals: [],
  })

beforeEach(() => {
  forgetSaved()
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

const slider = () => screen.findByRole('slider', { name: 'Action' })
/** Opens the link's page, as a visit from Your Replays would; Back returns there. */
const openLink = async (path: string) => {
  cleanup()
  openReplay(path, ['/'])
}
const opened = async () => {
  await slider()
  await waitFor(() => expect(currentAddress()).toMatch(/^\/replay\/[^/?]+$/))
  return currentAddress().slice('/replay/'.length)
}

const pickSample = (zone: HTMLElement, name: RegExp) => {
  const select = within(zone).getByRole('combobox', { name: 'Sample' }) as HTMLSelectElement
  const option = within(select).getByRole('option', { name }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
}

/** Festival Lead imported from its Live log, the sixth prize filled in as Switch. */
async function importFestivalLead() {
  openReplay()
  const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
  pickSample(live, /Festival Lead/)
  fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
  fireEvent.click(await screen.findByRole('button', { name: 'Start' }))
  const banner = await screen.findByRole('region', { name: 'Import question' })
  fireEvent.click(screen.getByRole('button', { name: 'Unknown prize. Fill it in' }))
  const choose = screen.getByRole('region', { name: 'What was this prize?' })
  fireEvent.click(within(choose).getByRole('button', { name: /^Switch/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
  fireEvent.click(within(banner).getByRole('button', { name: 'Finish' }))
  await finished()
}

describe('Opening a share link', () => {
  it('a finished import: its sharer’s unedited copy opens; another browser gets a copy that still offers Change answers', async () => {
    stubServer()
    await importFestivalLead()
    const mine = currentAddress()
    pickMenuItem('File', 'Share link…')
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Create link' }))
    const field = await within(shareDialog()).findByRole('textbox', { name: 'Link' })
    const link = new URL((field as HTMLInputElement).value)
    await waitFor(async () => expect((await allSaved())[0].shares).toHaveLength(1))
    await openLink(link.pathname)
    expect(`/replay/${await opened()}`).toBe(mine)
    expect(await allSaved()).toHaveLength(1)
    // Another browser: nothing saved.
    forgetSaved()
    await openLink(link.pathname)
    const copy = await opened()
    expect(`/replay/${copy}`).not.toBe(mine)
    const saved = await allSaved()
    expect(saved).toHaveLength(1)
    expect(saved[0].session).toMatchObject({ kind: 'import', stage: 'done' })
    expect(saved[0].shares).toEqual([expect.not.objectContaining({ token: expect.anything() })])
    // Opened again, unedited: the same copy.
    await openLink(link.pathname)
    expect(await opened()).toBe(copy)
    expect(await allSaved()).toHaveLength(1)
  })

  it('a link never opened here is saved under the sharer’s name, holding the link without a token', async () => {
    const server = stubServer()
    server.links.set('abcdefghijk', await gzip(sharedFile()))
    await openLink('/s/abcdefghijk')
    expect(await screen.findByText('Opening a shared Replay…')).toBeInTheDocument()
    const id = await opened()
    const saved = await allSaved()
    expect(saved).toHaveLength(1)
    expect(saved[0].id).toBe(id)
    expect(saved[0].name).toBe('Dragapult vs Gardevoir - Dec 1')
    expect(saved[0].shares).toEqual([
      {
        id: 'abcdefghijk',
        fingerprint: expect.stringMatching(/^[0-9a-f]+$/),
        when: expect.any(Number),
      },
    ])
    expect(saved[0].session.kind).toBe('replay')
    expect(saved[0].session.replay.notes).toEqual([{ node: null, text: 'Look at turn 2' }])
    expect(screen.getByRole('button', { name: 'Dragapult vs Gardevoir - Dec 1' })).toBeVisible()
  })

  it('opened again unedited (a rename doesn’t count), the same Saved Replay opens', async () => {
    const server = stubServer()
    server.links.set('abcdefghijk', await gzip(sharedFile()))
    await openLink('/s/abcdefghijk')
    const first = await opened()
    fireEvent.click(screen.getByRole('button', { name: 'Dragapult vs Gardevoir - Dec 1' }))
    const name = screen.getByRole('textbox', { name: 'Replay name' })
    fireEvent.change(name, { target: { value: 'My copy' } })
    fireEvent.keyDown(name, { key: 'Enter' })
    await waitFor(async () => expect((await allSaved())[0].name).toBe('My copy'))
    await openLink('/s/abcdefghijk')
    expect(await opened()).toBe(first)
    expect(await allSaved()).toHaveLength(1)
  })

  it('opened again after an edit, a fresh copy is saved and opened; the edited one stays', async () => {
    const server = stubServer()
    server.links.set('abcdefghijk', await gzip(sharedFile()))
    await openLink('/s/abcdefghijk')
    const first = await opened()
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    writeNote('my own note')
    await waitFor(async () =>
      expect((await allSaved())[0].session.replay.notes).toContainEqual({
        node: expect.any(Number),
        text: 'my own note',
      }),
    )
    await openLink('/s/abcdefghijk')
    const second = await opened()
    expect(second).not.toBe(first)
    const saved = await allSaved()
    expect(saved).toHaveLength(2)
    const edited = saved.find((s) => s.id === first)!
    const fresh = saved.find((s) => s.id === second)!
    expect(edited.session.replay.notes).toContainEqual(
      expect.objectContaining({ text: 'my own note' }),
    )
    expect(fresh.session.replay.notes).toEqual([{ node: null, text: 'Look at turn 2' }])
    expect(fresh.name).toBe('Dragapult vs Gardevoir - Dec 1')
  })

  it('the sharer’s own Replay opens from its link unedited, at ?at or where it was left; edited, a copy', async () => {
    stubServer()
    seedReplay({ record: JSON.parse(liveGame) })
    openReplay()
    fireEvent.change(await slider(), { target: { value: '20' } })
    await waitFor(async () => expect(await savedAt()).toEqual(expect.any(Number)), {
      timeout: 3000,
    })
    const mine = currentAddress()
    pickMenuItem('File', 'Share link…')
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Create link' }))
    const field = await within(shareDialog()).findByRole('textbox', { name: 'Link' })
    fireEvent.click(within(shareDialog()).getByRole('checkbox'))
    const link = new URL((field as HTMLInputElement).value)
    expect(link.search).toMatch(/^\?at=\d+$/)
    await waitFor(async () => expect((await allSaved())[0].shares).toHaveLength(1))

    // With ?at, at that node; with ?at past the record's end, the start.
    await openLink(`${link.pathname}?at=999999`)
    expect(`/replay/${await opened()}`).toBe(mine)
    expect(await slider()).toHaveValue('0')
    await openLink(`${link.pathname}${link.search}`)
    expect(`/replay/${await opened()}`).toBe(mine)
    expect(await slider()).toHaveValue('20')
    // Moved elsewhere and left, then the link without ?at: where it was left.
    fireEvent.change(await slider(), { target: { value: '7' } })
    cleanup()
    await openLink(link.pathname)
    expect(`/replay/${await opened()}`).toBe(mine)
    expect(await slider()).toHaveValue('7')
    expect(await allSaved()).toHaveLength(1)

    // Edited by the sharer: their link opens a copy of what was shared, at ?at's node.
    writeNote('added after sharing')
    await waitFor(async () =>
      expect((await allSaved())[0].session.replay.notes).toContainEqual(
        expect.objectContaining({ text: 'added after sharing' }),
      ),
    )
    await openLink(`${link.pathname}${link.search}`)
    const copy = await opened()
    expect(`/replay/${copy}`).not.toBe(mine)
    expect(await slider()).toHaveValue('20')
    const saved = await allSaved()
    expect(saved).toHaveLength(2)
    const made = saved.find((s) => s.id === copy)!
    expect(made.session.replay.notes).toEqual([])
    expect(made.shares).toEqual([expect.not.objectContaining({ token: expect.anything() })])
  })

  it('a new copy with ?at outside the record opens at the start', async () => {
    const server = stubServer()
    server.links.set('abcdefghijk', await gzip(sharedFile()))
    await openLink('/s/abcdefghijk?at=999999')
    await opened()
    expect(await slider()).toHaveValue('0')
  })

  it('the address is replaced: Back goes where the visit came from, not to the link', async () => {
    const server = stubServer()
    server.links.set('abcdefghijk', await gzip(sharedFile()))
    await openLink('/s/abcdefghijk')
    await opened()
    goBack()
    await waitFor(() => expect(currentAddress()).toBe('/'))
    await screen.findByRole('region', { name: 'Your Replays' })
    expect(server.gets).toBe(1)
    expect(await allSaved()).toHaveLength(1)
  })

  it.each([
    [
      'full',
      fillStorage,
      "This Replay isn't saved: this browser's storage for porylabs is full. Leaving or reloading loses it. Export it to keep a copy, or delete a Replay you don't need.",
    ],
    [
      'unavailable',
      turnOffStorage,
      "This Replay isn't saved: this browser isn't keeping data for porylabs (a private window, or site data blocked). Leaving or reloading loses it. Export it to keep a copy.",
    ],
  ] as const)('storage %s: it opens unsaved, saying so', async (_, refuse, message) => {
    const server = stubServer()
    server.links.set('abcdefghijk', await gzip(sharedFile()))
    refuse()
    await openLink('/s/abcdefghijk')
    await opened()
    expect(await screen.findByRole('alert')).toHaveTextContent(message)
    expect(screen.getByRole('button', { name: 'Dragapult vs Gardevoir - Dec 1' })).toBeVisible()
  })

  it.each([
    ['a missing link', null, "This link doesn't exist, or its sharer stopped sharing it."],
    ['offline', 'offline', "Couldn't reach porylabs: you may be offline."],
    [
      'a file from a newer version',
      'newer',
      'This Replay file is from a newer version of porylabs and can’t be opened here.',
    ],
  ] as const)('%s says so, over the Your Replays list', async (_, kind, message) => {
    const server = stubServer()
    if (kind === 'offline') server.offline = true
    if (kind === 'newer') server.links.set('abcdefghijk', await gzip(sharedFile('x', 99)))
    if (kind === 'offline') server.links.set('abcdefghijk', await gzip(sharedFile()))
    await openLink('/s/abcdefghijk')
    expect(await screen.findByText(message)).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 1, name: 'Your Replays' })).toBeVisible()
    expect(screen.queryByRole('button', { name: 'File' })).toBeNull()
    expect(await screen.findByRole('region', { name: 'Your Replays' })).toBeVisible()
    expect(screen.queryByRole('link', { name: 'Your Replays' })).toBeNull()
    expect(await allSaved()).toHaveLength(0)
  })
})
