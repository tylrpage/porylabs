// File ▸ Share link… (docs/replay-viewer.md, "Share links (M6.5)"): the dialog says what gets
// sent, Create link uploads the gzipped Replay file and shows the link with Copy, Open at this
// position adds ?at, an unchanged Replay shows its link again without uploading, and the
// links stay with the Saved Replay, never in its Replay file. The network and the clipboard
// are faked.
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import fleadLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import fleadDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'
import cardsJson from '../../public/data/cards.json?raw'
import {
  exportReplay,
  forgetSaved,
  openMenu,
  openReplay,
  pickMenuItem,
  reloadReplay,
  savedAt,
  savedShares,
  seedImport,
  seedReplay,
  shareDialog,
  writeNote,
} from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

/** POST /api/share answered by `answer` (each body recorded, unzipped); the site's data
 *  otherwise. */
function stubShare(answer: (n: number) => Promise<Response>) {
  const sent: { type: string | null; file: string }[] = []
  const data = fixtureFetch(cardsJson)
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      if (url !== '/api/share') return data(url)
      expect(init?.method).toBe('POST')
      const unzipped = new Response(init?.body as ArrayBuffer).body!.pipeThrough(
        new DecompressionStream('gzip'),
      )
      sent.push({
        type: new Headers(init?.headers).get('Content-Type'),
        file: await new Response(unzipped).text(),
      })
      return answer(sent.length)
    }),
  )
  return sent
}

const made = (n: number) =>
  new Response(JSON.stringify({ id: `link${n}abcde`, token: `token${n}` }), { status: 201 })

let clipboard: string[]
beforeEach(() => {
  forgetSaved()
  clipboard = []
  Object.defineProperty(navigator, 'clipboard', {
    configurable: true,
    value: { writeText: async (text: string) => void clipboard.push(text) },
  })
})
afterEach(() => {
  vi.unstubAllGlobals()
})

const origin = window.location.origin
const openGame = async () => {
  seedReplay({ record: JSON.parse(liveGame) })
  openReplay()
  return screen.findByRole('slider', { name: 'Action' })
}
const openShare = () => pickMenuItem('File', 'Share link…')
const createLink = () =>
  fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Create link' }))
const linkField = () => within(shareDialog()).findByRole('textbox', { name: 'Link' })
const close = () => {
  fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Close' }))
  expect(screen.queryByRole('dialog', { name: 'Share link' })).toBeNull()
}

describe('File ▸ Share link…', () => {
  it('sits beside Export', async () => {
    stubShare(async (n) => made(n))
    await openGame()
    const items = [...openMenu('File').querySelectorAll('[role=menuitem], hr')].map((i) =>
      i.tagName === 'HR' ? '|' : i.textContent,
    )
    expect(items.slice(0, 5)).toEqual(['New…', '|', 'Export', 'Share link…', '|'])
  })

  it('says what gets sent before uploading anything', async () => {
    const sent = stubShare(async (n) => made(n))
    await openGame()
    openShare()
    expect(shareDialog()).toHaveTextContent(
      "Share link uploads a copy of this Replay to porylabs' database: the game, goals, notes, decklist, and an import's log (with usernames replaced). Anyone with the link can open a copy. Editing this Replay afterwards doesn't change the link's copy.",
    )
    expect(within(shareDialog()).queryByRole('textbox', { name: 'Link' })).toBeNull()
    expect(sent).toHaveLength(0)
  })

  it('Create link uploads the gzipped Replay file and shows /s/<id> with Copy', async () => {
    const sent = stubShare(async (n) => made(n))
    await openGame()
    const exported = await exportReplay()
    openShare()
    createLink()
    expect(await linkField()).toHaveValue(`${origin}/s/link1abcde`)
    expect(sent).toHaveLength(1)
    expect(sent[0].type).toBe('application/gzip')
    expect(sent[0].file).toBe(exported.text)
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Copy' }))
    expect(await within(shareDialog()).findByRole('button', { name: 'Copied' })).toBeVisible()
    expect(clipboard).toEqual([`${origin}/s/link1abcde`])
  })

  it('a browser that refuses the clipboard: Copy says so and leaves the link selected', async () => {
    stubShare(async (n) => made(n))
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: () => Promise.reject(new DOMException('denied', 'NotAllowedError')) },
    })
    await openGame()
    openShare()
    createLink()
    const field = await linkField()
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Copy' }))
    expect(await within(shareDialog()).findByRole('alert')).toHaveTextContent(
      "Your browser didn't let porylabs copy the link. It's selected, so you can copy it yourself.",
    )
    expect(within(shareDialog()).getByRole('button', { name: 'Copy' })).toBeVisible()
    const input = field as HTMLInputElement
    expect([input.selectionStart, input.selectionEnd]).toEqual([0, input.value.length])
  })

  it("Open at this position, off by default and in the player's own turn count, adds ?at", async () => {
    stubShare(async (n) => made(n))
    const slider = await openGame()
    fireEvent.change(slider, { target: { value: '20' } })
    // The turn the caption shows there, as the player counts it.
    const turn = document.querySelector('.replay-position strong')!.textContent!
    expect(turn).toMatch(/^(Your|Opponent's) turn \d+$/)
    await waitFor(async () => expect(await savedAt()).toEqual(expect.any(Number)), {
      timeout: 3000,
    })
    const node = (await savedAt()) as number
    openShare()
    createLink()
    const field = await linkField()
    const box = within(shareDialog()).getByRole('checkbox', {
      name: `Open at this position (${turn.charAt(0).toLowerCase()}${turn.slice(1)})`,
    })
    expect(box).not.toBeChecked()
    expect(field).toHaveValue(`${origin}/s/link1abcde`)
    fireEvent.click(box)
    expect(field).toHaveValue(`${origin}/s/link1abcde?at=${node}`)
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Copy' }))
    await waitFor(() => expect(clipboard).toEqual([`${origin}/s/link1abcde?at=${node}`]))
  })

  it('offers no position at the start', async () => {
    stubShare(async (n) => made(n))
    await openGame()
    openShare()
    createLink()
    await linkField()
    expect(within(shareDialog()).queryByRole('checkbox')).toBeNull()
  })

  it('keeps the link with the Saved Replay; its Replay file holds none of it', async () => {
    stubShare(async (n) => made(n))
    await openGame()
    openShare()
    createLink()
    await linkField()
    await waitFor(async () => expect(await savedShares()).toHaveLength(1))
    const [link] = (await savedShares())!
    expect(link).toEqual({
      id: 'link1abcde',
      token: 'token1',
      fingerprint: expect.stringMatching(/^[0-9a-f]+$/),
      when: expect.any(Number),
    })
    close()
    const exported = await exportReplay()
    expect(exported.text).not.toContain('link1abcde')
    expect(exported.text).not.toContain('token1')
    expect(JSON.parse(exported.text)).not.toHaveProperty('shares')
  })

  it('shows the same link again, uploading nothing, until the content changes', async () => {
    const sent = stubShare(async (n) => made(n))
    await openGame()
    openShare()
    createLink()
    await linkField()
    close()
    // Again, and after a reload: the same link, no upload.
    openShare()
    expect(await linkField()).toHaveValue(`${origin}/s/link1abcde`)
    close()
    await waitFor(async () => expect(await savedShares()).toHaveLength(1))
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    openShare()
    expect(await linkField()).toHaveValue(`${origin}/s/link1abcde`)
    expect(within(shareDialog()).queryByRole('button', { name: 'Create link' })).toBeNull()
    expect(sent).toHaveLength(1)
    close()
    // A rename doesn't change the content.
    fireEvent.click(screen.getByRole('button', { name: / - / }))
    const name = screen.getByRole('textbox', { name: 'Replay name' })
    fireEvent.change(name, { target: { value: 'Renamed' } })
    fireEvent.keyDown(name, { key: 'Enter' })
    openShare()
    expect(await linkField()).toHaveValue(`${origin}/s/link1abcde`)
    close()
    // A note does: Create link again, a new link.
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    writeNote('my note')
    openShare()
    expect(within(shareDialog()).queryByRole('textbox', { name: 'Link' })).toBeNull()
    createLink()
    expect(await linkField()).toHaveValue(`${origin}/s/link2abcde`)
    expect(sent).toHaveLength(2)
    await waitFor(async () => expect(await savedShares()).toHaveLength(2))
  })

  it.each([
    ['offline', "Couldn't reach porylabs: you may be offline."],
    [429, 'Too many links made in the last minute. Try again shortly.'],
    [413, 'This Replay is too big to share. Export it instead.'],
    [500, "The link couldn't be made. Try again shortly."],
  ] as const)('a failed upload (%s) says why', async (status, why) => {
    stubShare(async () => {
      if (status === 'offline') throw new TypeError('Failed to fetch')
      return new Response('{}', { status })
    })
    await openGame()
    openShare()
    createLink()
    expect(await within(shareDialog()).findByRole('alert')).toHaveTextContent(why)
    expect(within(shareDialog()).getByRole('button', { name: 'Create link' })).toBeEnabled()
    expect(await savedShares()).toBeUndefined()
  })

  it('shares an import at its questions, as Export would', async () => {
    const sent = stubShare(async (n) => made(n))
    seedImport({
      kind: 'import',
      log: fleadLog,
      deck: fleadDeck,
      prizes: [],
      played: [],
      answers: [],
      stage: 'intro',
      at: 0,
    })
    openReplay()
    await screen.findByRole('button', { name: 'File' })
    const exported = await exportReplay()
    openShare()
    createLink()
    await linkField()
    expect(sent[0].file).toBe(exported.text)
    expect(within(shareDialog()).queryByRole('checkbox')).toBeNull()
    await act(async () => {})
  })
})
