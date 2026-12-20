// Stop sharing (docs/replay-viewer.md, "Share links (M6.5)"): the Share link dialog's Stop
// sharing (asked first, in the dialog) deletes the link from porylabs with its token and the
// Saved Replay forgets both; Earlier links lists the links this browser made for earlier
// contents, folded, each stoppable; a failed stop says why and keeps the link. Delete of a
// Replay holding links this browser made offers to stop them, from the menu bar and Your
// Replays alike. Links opened from someone else's share (no token) are never offered. The
// network is faked.
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import cardsJson from '../../public/data/cards.json?raw'
import type { ShareLink } from '../replay/share.ts'
import {
  allSaved,
  currentAddress,
  forgetSaved,
  openReplay,
  pickMenuItem,
  savedShares,
  seedReplay,
  shareDialog,
} from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

type Answer = number | 'offline'

/** The share API faked: POST makes `link<n>abcde` with `token<n>`; DELETE answers `stop`
 *  (204 by default) and is recorded with its token. The site's data otherwise. */
function stubServer() {
  const server = { stop: 204 as Answer, stopped: [] as { id: string; token: string | null }[] }
  let made = 0
  const data = fixtureFetch(cardsJson)
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      if (url === '/api/share') {
        made++
        return new Response(JSON.stringify({ id: `link${made}abcde`, token: `token${made}` }), {
          status: 201,
        })
      }
      const id = /^\/api\/share\/(.+)$/.exec(url)?.[1]
      if (!id) return data(url)
      expect(init?.method).toBe('DELETE')
      const auth = new Headers(init?.headers).get('Authorization')
      server.stopped.push({ id, token: auth?.replace(/^Bearer /, '') ?? null })
      if (server.stop === 'offline') throw new TypeError('Failed to fetch')
      return new Response(null, { status: server.stop })
    }),
  )
  return server
}

beforeEach(() => {
  forgetSaved()
})
afterEach(() => {
  vi.unstubAllGlobals()
})

const origin = window.location.origin
const march5 = new Date(2026, 2, 5, 12).getTime()
const feb1 = new Date(2026, 1, 1, 12).getTime()
/** Links this browser made for earlier contents, and one opened from someone else's share. */
const earlierA: ShareLink = { id: 'earlierAAAA', fingerprint: 'old1', when: feb1, token: 'tA' }
const earlierB: ShareLink = { id: 'earlierBBBB', fingerprint: 'old2', when: march5, token: 'tB' }
const opened: ShareLink = { id: 'openedCCCCC', fingerprint: 'old3', when: march5 }

const openGame = async (shares?: ShareLink[]) => {
  seedReplay({ record: JSON.parse(liveGame) }, shares)
  openReplay()
  await screen.findByRole('slider', { name: 'Action' })
}
const openShare = () => pickMenuItem('File', 'Share link…')
const inDialog = () => within(shareDialog())
const createLink = async () => {
  fireEvent.click(inDialog().getByRole('button', { name: 'Create link' }))
  await inDialog().findByRole('textbox', { name: 'Link' })
  await waitFor(async () => expect(await savedShares()).toContainEqual(made1))
}
const made1 = expect.objectContaining({ id: 'link1abcde', token: 'token1' })
/** The confirmation Stop sharing opens in the dialog. */
const askStop = () => inDialog().getByRole('group', { name: 'Stop sharing this link?' })
const stopSharing = (within_: HTMLElement) =>
  fireEvent.click(within(within_).getByRole('button', { name: 'Stop sharing' }))
const linkRow = () => shareDialog().querySelector<HTMLElement>('.share-link')!

describe('Stop sharing in the Share link dialog', () => {
  it('asks in the dialog, then deletes the link with its token and forgets both', async () => {
    const server = stubServer()
    await openGame()
    openShare()
    await createLink()
    stopSharing(shareDialog())
    expect(askStop()).toHaveTextContent(
      "Anyone who opens this link will get 'not found'. Copies already opened stay theirs.",
    )
    // Cancel keeps it.
    fireEvent.click(within(askStop()).getByRole('button', { name: 'Cancel' }))
    expect(inDialog().queryByRole('group', { name: 'Stop sharing this link?' })).toBeNull()
    expect(server.stopped).toEqual([])
    expect(inDialog().getByRole('textbox', { name: 'Link' })).toHaveValue(`${origin}/s/link1abcde`)

    stopSharing(shareDialog())
    stopSharing(askStop())
    expect(await inDialog().findByRole('button', { name: 'Create link' })).toBeEnabled()
    expect(inDialog().queryByRole('textbox', { name: 'Link' })).toBeNull()
    expect(server.stopped).toEqual([{ id: 'link1abcde', token: 'token1' }])
    await waitFor(async () => expect(await savedShares()).toEqual([]))
  })

  it.each([
    ['offline', "Couldn't reach porylabs: you may be offline."],
    [500, "The link couldn't be stopped. Try again shortly."],
  ] as const)(
    'a failed stop (%s) says why and keeps the link and its token',
    async (answer, why) => {
      const server = stubServer()
      await openGame()
      openShare()
      await createLink()
      server.stop = answer
      stopSharing(shareDialog())
      stopSharing(askStop())
      expect(await inDialog().findByRole('alert')).toHaveTextContent(why)
      expect(server.stopped).toHaveLength(1)
      expect(inDialog().getByRole('textbox', { name: 'Link' })).toHaveValue(
        `${origin}/s/link1abcde`,
      )
      expect(within(linkRow()).getByRole('button', { name: 'Stop sharing' })).toBeEnabled()
      expect(await savedShares()).toEqual([made1])
    },
  )

  it('lists earlier links, folded, each with when it was made and its own Stop sharing', async () => {
    const server = stubServer()
    await openGame([earlierA, opened, earlierB])
    openShare()
    const summary = inDialog().getByText('Earlier links to this Replay (2)')
    const earlier = summary.closest('details')!
    expect(earlier).not.toHaveAttribute('open')
    fireEvent.click(summary)
    const items = within(earlier).getAllByRole('listitem')
    // Newest first; the link opened from someone else's share isn't listed.
    expect(items[0]).toHaveTextContent(`${origin}/s/earlierBBBB`)
    expect(items[0]).toHaveTextContent(/Made Mar 5/)
    expect(items[1]).toHaveTextContent(`${origin}/s/earlierAAAA`)
    expect(items[1]).toHaveTextContent(/Made Feb 1/)
    expect(earlier).not.toHaveTextContent('openedCCCCC')

    stopSharing(items[1])
    stopSharing(within(items[1]).getByRole('group', { name: 'Stop sharing this link?' }))
    await waitFor(() =>
      expect(inDialog().getByText('Earlier links to this Replay (1)')).toBeInTheDocument(),
    )
    expect(server.stopped).toEqual([{ id: 'earlierAAAA', token: 'tA' }])
    await waitFor(async () => expect(await savedShares()).toEqual([opened, earlierB]))
    // The dialog still offers Create link for what's there now.
    expect(inDialog().getByRole('button', { name: 'Create link' })).toBeEnabled()
  })

  it('lists no earlier links when this browser made none', async () => {
    stubServer()
    await openGame([opened])
    openShare()
    expect(inDialog().queryByText(/Earlier links/)).toBeNull()
    await createLink()
    expect(inDialog().queryByText(/Earlier links/)).toBeNull()
  })
})

describe('Delete of a Replay with links this browser made', () => {
  const askDelete = () => screen.getByRole('dialog', { name: 'Delete this Replay?' })
  const offer = (from: HTMLElement) =>
    within(from).getByRole('checkbox', { name: 'Also stop sharing its 2 links?' })

  it('File ▸ Delete… offers to stop them, ticked; ticked, each is stopped, then it goes', async () => {
    const server = stubServer()
    await openGame([earlierA, opened, earlierB])
    pickMenuItem('File', 'Delete…')
    expect(offer(askDelete())).toBeChecked()
    fireEvent.click(within(askDelete()).getByRole('button', { name: 'Delete' }))
    await waitFor(() => expect(currentAddress()).toBe('/'))
    expect(server.stopped).toEqual([
      { id: 'earlierAAAA', token: 'tA' },
      { id: 'earlierBBBB', token: 'tB' },
    ])
    expect(await allSaved()).toEqual([])
  })

  it('unticked, stops none', async () => {
    const server = stubServer()
    await openGame([earlierA, opened, earlierB])
    pickMenuItem('File', 'Delete…')
    fireEvent.click(offer(askDelete()))
    fireEvent.click(within(askDelete()).getByRole('button', { name: 'Delete' }))
    await waitFor(() => expect(currentAddress()).toBe('/'))
    expect(server.stopped).toEqual([])
    expect(await allSaved()).toEqual([])
  })

  it("a failed stop says why and keeps the Replay with the links it couldn't stop", async () => {
    const server = stubServer()
    server.stop = 'offline'
    await openGame([earlierA, opened, earlierB])
    pickMenuItem('File', 'Delete…')
    fireEvent.click(within(askDelete()).getByRole('button', { name: 'Delete' }))
    expect(await within(askDelete()).findByRole('alert')).toHaveTextContent(
      "Couldn't reach porylabs: you may be offline. The Replay wasn't deleted.",
    )
    expect(currentAddress()).toMatch(/^\/replay\//)
    expect(await savedShares()).toEqual([earlierA, opened, earlierB])
  })

  it("doesn't ask about links opened from someone else's share", async () => {
    stubServer()
    await openGame([opened])
    pickMenuItem('File', 'Delete…')
    expect(within(askDelete()).queryByRole('checkbox')).toBeNull()
  })

  describe('from Your Replays', () => {
    const openList = async (shares: ShareLink[]) => {
      seedReplay({ record: JSON.parse(liveGame) }, shares)
      openReplay('/')
      const [row] = within(await screen.findByRole('list')).getAllByRole('listitem')
      fireEvent.click(within(row).getByRole('button', { name: 'Delete' }))
      return within(row).getByRole('group', { name: 'Delete this Replay?' })
    }
    const confirmDelete = (ask: HTMLElement) =>
      fireEvent.click(within(ask).getByRole('button', { name: 'Delete' }))

    it('offers to stop them, ticked; ticked, each is stopped, then it goes', async () => {
      const server = stubServer()
      const ask = await openList([earlierA, opened, earlierB])
      expect(offer(ask)).toBeChecked()
      confirmDelete(ask)
      await waitFor(async () => expect(await allSaved()).toEqual([]))
      expect(server.stopped.map((s) => s.id)).toEqual(['earlierAAAA', 'earlierBBBB'])
      expect(screen.queryByRole('listitem')).toBeNull()
    })

    it('unticked, stops none', async () => {
      const server = stubServer()
      const ask = await openList([earlierA, opened, earlierB])
      fireEvent.click(offer(ask))
      confirmDelete(ask)
      await waitFor(async () => expect(await allSaved()).toEqual([]))
      expect(server.stopped).toEqual([])
    })

    it("a failed stop says why and keeps the Replay with the links it couldn't stop", async () => {
      const server = stubServer()
      server.stop = 500
      const ask = await openList([earlierA, opened, earlierB])
      confirmDelete(ask)
      expect(await within(ask).findByRole('alert')).toHaveTextContent(
        "The link couldn't be stopped. Try again shortly. The Replay wasn't deleted.",
      )
      expect(await savedShares()).toEqual([earlierA, opened, earlierB])
      expect(screen.getAllByRole('listitem')).toHaveLength(1)
    })

    it("doesn't ask about links opened from someone else's share", async () => {
      stubServer()
      const ask = await openList([opened])
      expect(within(ask).queryByRole('checkbox')).toBeNull()
    })
  })
})
