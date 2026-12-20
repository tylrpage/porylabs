// Your Replays (docs/replay-viewer.md, "Getting in and out (M6.3)"): every Replay saved in this
// browser, listed on the home page, each open at /replay/<id>. The record is the solver's
// tiny-deck game: your turn 1 after the draw is its last node (9).
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { FakeWorker } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import type { ReplayGoal } from '../replay/replay.ts'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'
import alakazamDeck from '../../../solver/tests/fixtures/live/alakazam-mabomasnow.deck.txt?raw'
import {
  exportReplay,
  fillStorage,
  forgetSaved,
  goBack,
  goHome,
  noteStrip,
  openFile,
  openReplay,
  reloadReplay,
  savedAt,
  seedOldSession,
  seedSaved,
  seedReplay,
  turnOffStorage,
  writeNote,
} from './replayTestPage.tsx'

// New game from a decklist is off for now (features.ts); these tests keep it working.
vi.mock('../replay/features.ts', () => ({ NEW_FROM_DECKLIST: true }))

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  FakeWorker.all = []
  forgetSaved()
  vi.stubGlobal('Worker', FakeWorker)
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async (url: string) =>
        new Response(url.endsWith('card-support.json') ? '{"version":1,"cards":{}}' : cardsJson),
    ),
  )
})
afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

const goal: ReplayGoal = {
  id: 0,
  node: 9,
  rows: [[{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }]],
  horizon: 'thisTurn',
}
const tiny = (text: string) =>
  seedReplay({ record: JSON.parse(tinyDeck), notes: [{ node: 9, text }], goals: [goal] })

const rows = async () => {
  const list = await screen.findByRole('list')
  return within(list).getAllByRole('listitem')
}
const rowLink = (row: HTMLElement) => within(row).getByRole('link')
const toEnd = async () =>
  fireEvent.keyDown(await screen.findByRole('slider', { name: 'Action' }), { key: 'End' })

describe('Your Replays', () => {
  it('reopens a Replay from its row with its goals and notes, and Back returns to the list', async () => {
    tiny('First note')
    openReplay('/')
    expect(
      await screen.findByText('Kept in this browser only. Export a Replay to keep a copy.'),
    ).toBeInTheDocument()
    const [row] = await rows()
    expect(rowLink(row)).toHaveTextContent(/^Replay - /)
    expect(row).toHaveTextContent(/Opened /)
    fireEvent.click(rowLink(row))

    // A note added here is kept too.
    await toEnd()
    expect(noteStrip()).toHaveAccessibleName('Note: First note')
    writeNote('Changed note')

    goBack()
    fireEvent.click(rowLink((await rows())[0]))
    await toEnd()
    expect(noteStrip()).toHaveAccessibleName('Note: Changed note')
    fireEvent.click(screen.getByRole('button', { name: 'Calculate' }))
    const sheet = screen.getByRole('dialog', { name: 'Calculate' })
    expect(within(sheet).getAllByRole('article')).toHaveLength(1)
  })

  it('reopens a Replay at the node it was left on, from its row and after a reload', async () => {
    tiny('left here')
    openReplay()
    const slider = () => screen.getByRole<HTMLInputElement>('slider', { name: 'Action' })
    await screen.findByRole('slider', { name: 'Action' })
    expect(slider().value).toBe('0')
    for (let i = 0; i < 3; i++) fireEvent.keyDown(window, { key: 'ArrowRight' })
    expect(slider().value).toBe('3')
    const left = slider().getAttribute('aria-valuetext')
    // Written once the board stops, not on every step.
    expect(await savedAt()).toBeUndefined()
    await waitFor(async () => expect(await savedAt()).toBe(2), { timeout: 3000 })

    goHome()
    fireEvent.click(rowLink((await rows())[0]))
    await screen.findByRole('slider', { name: 'Action' })
    expect(slider().value).toBe('3')
    expect(slider()).toHaveAttribute('aria-valuetext', left)

    // The node shown is kept as it changes: the end, after a reload.
    await toEnd()
    const end = slider().value
    expect(end).not.toBe('3')
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    expect(slider().value).toBe(end)
  })

  it('lists every Saved Replay, the one opened last first', async () => {
    const first = tiny('first')
    const second = tiny('second')
    // Opening the first one makes it the most recent.
    openReplay(`/replay/${first}`)
    await screen.findByRole('slider', { name: 'Action' })
    goHome()
    const [top, next] = await rows()
    expect(rowLink(top)).toHaveAttribute('href', `/replay/${first}`)
    expect(rowLink(next)).toHaveAttribute('href', `/replay/${second}`)
  })

  it('Sort orders the list by last opened, made, title or matchup, and the choice stays', async () => {
    const session = {
      kind: 'replay' as const,
      replay: { record: JSON.parse(tinyDeck), notes: [], goals: [] },
    }
    const day = (d: number) => new Date(2026, 11, d)
    // Dragapult ex, Alakazam and Pikachu ex.
    const [dragapult, alakazam, pikachu] = ['TWM-130', 'MEG-56', 'SSP-57']
    await seedSaved(session, 'beta', day(5), {
      created: day(1),
      pictures: { yours: dragapult, theirs: pikachu },
    })
    await seedSaved(session, 'Alpha', day(2), { pictures: { yours: dragapult, theirs: alakazam } })
    await seedSaved(session, 'gamma', day(3), { pictures: { yours: alakazam, theirs: null } })
    await seedSaved(session, 'delta', day(4))
    openReplay('/')
    const names = async () => (await rows()).map((row) => rowLink(row).textContent)
    const sort = await screen.findByRole('combobox', { name: 'Sort' })
    expect(sort).toHaveDisplayValue('Last opened')
    expect(await names()).toEqual(['beta', 'delta', 'gamma', 'Alpha'])
    fireEvent.change(sort, { target: { value: 'created' } })
    expect(await names()).toEqual(['delta', 'gamma', 'Alpha', 'beta'])
    fireEvent.change(sort, { target: { value: 'title' } })
    expect(await names()).toEqual(['Alpha', 'beta', 'delta', 'gamma'])
    // Your deck, then theirs; a side with no Pokémon last.
    fireEvent.change(sort, { target: { value: 'matchup' } })
    await vi.waitFor(async () => expect(await names()).toEqual(['gamma', 'Alpha', 'beta', 'delta']))

    cleanup()
    openReplay('/')
    expect(await screen.findByRole('combobox', { name: 'Sort' })).toHaveDisplayValue('Matchup')
    await vi.waitFor(async () => expect(await names()).toEqual(['gamma', 'Alpha', 'beta', 'delta']))
  })

  it("pictures each side's main Pokémon once the Replay has opened; card backs before", async () => {
    tiny('x')
    openReplay('/')
    const pictures = async () => (await rows())[0].querySelector('.replay-pictures')!
    // Never opened since it was saved: no pictures yet, two backs.
    expect((await pictures()).querySelectorAll('.rc-back')).toHaveLength(2)
    fireEvent.click(rowLink((await rows())[0]))
    await screen.findByRole('slider', { name: 'Action' })
    goHome()
    // Opening made them: the tiny deck's Pokémon on your side; none of theirs is seen yet.
    await vi.waitFor(async () =>
      expect((await pictures()).querySelectorAll('.side-a img')).toHaveLength(1),
    )
    expect((await pictures()).querySelectorAll('.side-b .rc-back')).toHaveLength(1)
  })

  it('New opens the New dialog, and what opens there is a new Saved Replay', async () => {
    tiny('kept')
    openReplay('/')
    fireEvent.click(await screen.findByRole('button', { name: 'New' }))
    const zone = await screen.findByRole('region', { name: 'New game from a decklist' })
    fireEvent.change(within(zone).getByRole('textbox', { name: 'Decklist' }), {
      target: { value: alakazamDeck },
    })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    await screen.findByRole('slider', { name: 'Action' })
    // Back: the list, now with both.
    goBack()
    expect(await rows()).toHaveLength(2)
  })

  it("names a new game from its decklist's main Pokémon and the date", async () => {
    openReplay('/')
    fireEvent.click(await screen.findByRole('button', { name: 'New' }))
    const zone = await screen.findByRole('region', { name: 'New game from a decklist' })
    fireEvent.change(within(zone).getByRole('textbox', { name: 'Decklist' }), {
      target: { value: alakazamDeck },
    })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    await screen.findByRole('slider', { name: 'Action' })
    goBack()
    // 4 Abra and 4 Kadabra, no attacks yet: the Stage 1, at its highest evolution, Alakazam.
    const today = new Date().toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
    expect(within((await rows())[0]).getByRole('link')).toHaveTextContent(`Alakazam - ${today}`)
  })

  it('a star favorites a Replay, in the list and on its menu bar; favorites list first, each group in the sort', async () => {
    const session = {
      kind: 'replay' as const,
      replay: { record: JSON.parse(tinyDeck), notes: [], goals: [] },
    }
    const day = (d: number) => new Date(2026, 11, d)
    await seedSaved(session, 'Alpha', day(1))
    await seedSaved(session, 'beta', day(2))
    await seedSaved(session, 'gamma', day(3))
    await seedSaved(session, 'delta', day(4))
    openReplay('/')
    const names = async () => (await rows()).map((row) => rowLink(row).textContent)
    const star = (name: string) =>
      within(screen.getByRole('listitem', { name })).getByRole('button', { name: 'Favorite' })
    expect(await names()).toEqual(['delta', 'gamma', 'beta', 'Alpha'])
    expect(star('beta')).toHaveAttribute('aria-pressed', 'false')

    fireEvent.click(star('beta'))
    fireEvent.click(star('Alpha'))
    expect(star('beta')).toHaveAttribute('aria-pressed', 'true')
    expect(await names()).toEqual(['beta', 'Alpha', 'delta', 'gamma'])
    const sort = screen.getByRole('combobox', { name: 'Sort' })
    fireEvent.change(sort, { target: { value: 'title' } })
    expect(await names()).toEqual(['Alpha', 'beta', 'delta', 'gamma'])
    fireEvent.change(sort, { target: { value: 'opened' } })

    // The menu bar's star, left of the name, says and changes the same.
    fireEvent.click(rowLink(screen.getByRole('listitem', { name: 'beta' })))
    const barStar = await screen.findByRole('button', { name: 'Favorite' })
    expect(barStar).toHaveAttribute('aria-pressed', 'true')
    fireEvent.click(barStar)
    expect(barStar).toHaveAttribute('aria-pressed', 'false')

    // Kept after a reload; beta, opened last, leads the rest.
    cleanup()
    openReplay('/')
    expect(await names()).toEqual(['Alpha', 'beta', 'delta', 'gamma'])
    expect(star('Alpha')).toHaveAttribute('aria-pressed', 'true')
    expect(star('beta')).toHaveAttribute('aria-pressed', 'false')
  })

  it('Rename edits the name in place, as the menu bar does, and it stays after a reload', async () => {
    const id = tiny('named')
    openReplay('/')
    const first = () => within(screen.getByRole('list')).getAllByRole('listitem')[0]
    const name = () => rowLink(first())
    const rename = () => {
      fireEvent.click(within(first()).getByRole('button', { name: 'Rename' }))
      const field = within(first()).getByRole('textbox', { name: 'Replay name' })
      expect(field).toHaveFocus()
      return field
    }
    await rows()
    const old = name().textContent!
    expect(old).toMatch(/^Replay - /)

    // The field has no buttons of its own.
    let field = rename()
    const row = first()
    expect(within(row).queryByRole('button', { name: 'Save' })).toBeNull()
    expect(within(row).queryByRole('button', { name: 'Cancel' })).toBeNull()

    // Escape cancels.
    fireEvent.change(field, { target: { value: 'Not this' } })
    fireEvent.keyDown(field, { key: 'Escape' })
    expect(name()).toHaveTextContent(old)

    // An empty name keeps the old one.
    field = rename()
    fireEvent.change(field, { target: { value: '   ' } })
    fireEvent.keyDown(field, { key: 'Enter' })
    expect(name()).toHaveTextContent(old)

    // Enter saves, trimmed.
    field = rename()
    fireEvent.change(field, { target: { value: '  Locals round 3 ' } })
    fireEvent.keyDown(field, { key: 'Enter' })
    expect(name()).toHaveTextContent(/^Locals round 3$/)

    // Clicking away saves.
    field = rename()
    fireEvent.change(field, { target: { value: 'Locals round 4' } })
    fireEvent.blur(field)
    expect(name()).toHaveTextContent(/^Locals round 4$/)

    // Opening it doesn't rename it; the list after a reload keeps the new name.
    fireEvent.click(name())
    await screen.findByRole('slider', { name: 'Action' })
    cleanup()
    openReplay('/')
    const [after] = await rows()
    expect(rowLink(after)).toHaveTextContent(/^Locals round 4$/)
    expect(rowLink(after)).toHaveAttribute('href', `/replay/${id}`)
  })

  it('asks before Delete, in the page, and Delete removes the row', async () => {
    const kept = tiny('kept')
    const gone = tiny('gone')
    openReplay('/')
    const row = (await rows()).find((r) => rowLink(r).getAttribute('href') === `/replay/${gone}`)!
    fireEvent.click(within(row).getByRole('button', { name: 'Delete' }))
    const confirm = within(row).getByRole('group', { name: 'Delete this Replay?' })
    expect(screen.queryByRole('dialog')).toBeNull()
    fireEvent.click(within(confirm).getByRole('button', { name: 'Cancel' }))
    expect(await rows()).toHaveLength(2)

    fireEvent.click(within(row).getByRole('button', { name: 'Delete' }))
    fireEvent.click(
      within(within(row).getByRole('group', { name: 'Delete this Replay?' })).getByRole('button', {
        name: 'Delete',
      }),
    )
    const left = await rows()
    expect(left).toHaveLength(1)
    expect(rowLink(left[0])).toHaveAttribute('href', `/replay/${kept}`)
    // Gone from the browser too.
    openReplay(`/replay/${gone}`)
    expect(await screen.findByText("This Replay isn't saved in this browser.")).toBeInTheDocument()
  })

  it("says a Replay this browser doesn't have isn't saved here, on the home page's own look", async () => {
    const id = tiny('here')
    const { container } = openReplay('/replay/not-here')
    expect(await screen.findByText("This Replay isn't saved in this browser.")).toBeInTheDocument()
    expect(rowLink((await rows())[0])).toHaveAttribute('href', `/replay/${id}`)
    // As the home page: its heading, the site header (no Replay menu bar), its width.
    expect(screen.getByRole('heading', { level: 1, name: 'Your Replays' })).toBeVisible()
    expect(within(screen.getByRole('banner')).getByRole('link', { name: 'About' })).toBeVisible()
    expect(screen.queryByRole('button', { name: 'File' })).toBeNull()
    expect(container.querySelector('.shell')).not.toHaveClass('wide')
  })

  it('opens the one session kept before as the first Saved Replay', async () => {
    // As localStorage kept it, from before notes and goals.
    seedOldSession({ kind: 'replay', replay: { record: JSON.parse(tinyDeck) } })
    openReplay('/')
    const list = await rows()
    expect(list).toHaveLength(1)
    fireEvent.click(rowLink(list[0]))
    await screen.findByRole('slider', { name: 'Action' })
  })

  it('says so when the storage is full', async () => {
    tiny('note')
    openReplay()
    await toEnd()
    fillStorage()
    writeNote('')
    expect(await screen.findByRole('alert')).toHaveTextContent(
      "Couldn't save: this browser's storage for porylabs is full. Delete a Replay you don't need.",
    )
  })
})

describe('A new Replay the storage refuses', () => {
  const cases = [
    {
      storage: 'full',
      refuse: fillStorage,
      message:
        "This Replay isn't saved: this browser's storage for porylabs is full. Leaving or reloading loses it. Export it to keep a copy, or delete a Replay you don't need.",
    },
    {
      storage: 'turned off',
      refuse: turnOffStorage,
      message:
        "This Replay isn't saved: this browser isn't keeping data for porylabs (a private window, or site data blocked). Leaving or reloading loses it. Export it to keep a copy.",
    },
  ]

  const noReplays = async () => {
    goHome()
    expect(await screen.findByText('No Replays yet.')).toBeInTheDocument()
  }

  for (const { storage, refuse, message } of cases) {
    it(`opens a new game from a decklist unsaved when the storage is ${storage}, and Export keeps it`, async () => {
      openReplay('/')
      fireEvent.click(await screen.findByRole('button', { name: 'New' }))
      const zone = await screen.findByRole('region', { name: 'New game from a decklist' })
      fireEvent.change(within(zone).getByRole('textbox', { name: 'Decklist' }), {
        target: { value: alakazamDeck },
      })
      refuse()
      fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
      await screen.findByRole('slider', { name: 'Action' })
      expect(await screen.findByRole('alert')).toHaveTextContent(message)

      const file = await exportReplay()
      const today = new Date().toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
      expect(file.fileName).toBe(`Alakazam - ${today}.porylabs.json`)
      expect(JSON.parse(file.text)).toMatchObject({ format: 'porylabs-replay' })
      await noReplays()
    })

    it(`opens a new game unsaved when the storage is ${storage}`, async () => {
      openReplay('/replay/new')
      const zone = await screen.findByRole('region', { name: 'New game from a decklist' })
      fireEvent.change(within(zone).getByRole('textbox', { name: 'Decklist' }), {
        target: { value: alakazamDeck },
      })
      refuse()
      fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
      await screen.findByRole('slider', { name: 'Action' })
      expect(await screen.findByRole('alert')).toHaveTextContent(message)
      await noReplays()
    })

    it(`opens a file unsaved when the storage is ${storage}, and Export keeps it`, async () => {
      openReplay('/')
      await screen.findByText('No Replays yet.')
      refuse()
      openFile({ fileName: 'tiny.json', text: tinyDeck })
      await screen.findByRole('slider', { name: 'Action' })
      expect(await screen.findByRole('alert')).toHaveTextContent(message)
      // A change made here is in the export.
      await toEnd()
      writeNote('Kept by Export')
      const file = await exportReplay()
      expect(JSON.parse(file.text).notes).toEqual([{ node: 9, text: 'Kept by Export' }])
      await noReplays()
    })
  }
})
