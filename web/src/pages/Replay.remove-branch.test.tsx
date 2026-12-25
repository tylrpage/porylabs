// Removing a branch or a set-up board from a Replay (docs/adding-plays.md, "Removing a branch or a board"),
// through the page and the real WASM solver: what the question says, and where the page goes after.
import { cleanup, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver, type GameRecord, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import {
  exportReplay,
  finished,
  forgetSaved,
  goHome,
  openFile,
  openReplay,
  openSample,
  pickMenuItem,
  reloadReplay,
  reopenWithByHand,
  savedReplay,
  savedSession,
  shareDialog,
  writeNote,
} from './replayTestPage.tsx'

let solver: Solver
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  solver = await loadSolver(bytes)
})
beforeEach(() => {
  forgetSaved()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})
afterEach(() => vi.unstubAllGlobals())

const press = (name: string | RegExp) => fireEvent.click(screen.getByRole('button', { name }))
const slider = () => screen.getByRole('slider', { name: 'Action' })
const position = () => slider().getAttribute('aria-valuetext')
const goTo = (action: number) => fireEvent.change(slider(), { target: { value: String(action) } })
const active = (player = 'You') =>
  within(screen.getByRole('region', { name: player })).getByRole('button', { name: /^Active: / })
const removes = () => screen.queryByRole('button', { name: /^Remove (branch|board)$/ })
const question = () => within(screen.getByRole('dialog', { name: /^Remove this/ }))
const answer = (name: string) => fireEvent.click(question().getByRole('button', { name }))
/** 10 more damage on an Active Pokémon by hand after each of these nodes: yours, or the opponent's. */
const hurt = (record: GameRecord, after: number[], player = record.viewpoint as 0 | 1) =>
  after.reduce((r, node) => {
    const pokemon = solver.fold(r, node).players[player].active!.stack[0]
    return solver.addByHand(r, node, [{ type: 'counters', pokemon, count: 1 }])
  }, record)
const byLog = (name: RegExp) => {
  press('Log')
  const log = within(screen.getByRole('dialog', { name: 'Log' }))
  fireEvent.click(log.getByRole('button', { name }))
  fireEvent.click(log.getByRole('button', { name: 'Close' }))
}
/** The same where there are several: the entry at `index`. */
const byLogAt = (name: RegExp, index: number) => {
  press('Log')
  const log = within(screen.getByRole('dialog', { name: 'Log' }))
  fireEvent.click(log.getAllByRole('button', { name }).at(index)!)
  fireEvent.click(log.getByRole('button', { name: 'Close' }))
}
const addGoal = () => {
  press('Calculate')
  const sheet = within(screen.getByRole('dialog', { name: 'Calculate' }))
  fireEvent.click(sheet.getByRole('button', { name: 'Find odds' }))
  fireEvent.click(sheet.getByRole('button', { name: 'Close' }))
}

/** The sample Live game from when it could be changed by hand, with 10 more damage on your Active after each of
 *  these nodes (`n`: the number of its own), with Play open just after the opponent's first attack, 10 damage on
 *  your Active. Returns the game as it was, and `n`. */
async function inAGame(after: (n: number) => number[] = () => []) {
  openReplay()
  await openSample(/PTCG Live game/)
  const game = await savedReplay()
  const n = game.record.nodes.length
  await reopenWithByHand((record) => hurt(record, after(n)))
  goTo(20)
  press('Play')
  return { game, n }
}

describe('Remove', () => {
  it('a branch: says what goes, Cancel keeps it all, and after it the page is where it left from', async () => {
    const { game, n } = await inAGame((n) => [19, n])
    writeNote('The game’s')
    byLog(/↳ Branch/)
    fireEvent.keyDown(window, { key: 'End' })
    writeNote('What if')
    press('Remove branch')
    expect(question().getByText(/2 changes by hand and 1 note/)).toBeInTheDocument()
    answer('Cancel')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(active()).toHaveAccessibleName(/, 30 damage/)
    expect((await savedReplay()).record.nodes).toHaveLength(n + 2)

    press('Remove branch')
    answer('Remove')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(active()).toHaveAccessibleName(/, 10 damage/)
    expect(position()).toMatch(/^Action 20 of/)
    expect(await savedReplay()).toEqual({
      ...game,
      notes: [{ node: 19, text: 'The game’s' }],
    })
    expect(removes()).toBeNull()
  })

  it('the game’s own line offers none, what was added past its end neither', async () => {
    openReplay()
    await openSample(/PTCG Live game/)
    const n = (await savedReplay()).record.nodes.length
    await reopenWithByHand((record) =>
      hurt(record, [n - 1], (1 - Number(record.viewpoint)) as 0 | 1),
    )
    press('Play')
    for (const at of [0, 20, n, n + 1]) {
      goTo(at)
      expect(removes(), `action ${at}`).toBeNull()
    }
    expect(position()).toMatch(/^Action (\d+) of \1,/)
  })

  it('a rearranged board: then the game’s last position, with the branch and its own board as they were', async () => {
    const { n } = await inAGame(() => [19])
    // A board with damage added in its placing; then a board set up from the branch, with a note.
    press('Set up from here')
    press('Damage')
    fireEvent.click(active())
    expect(screen.getByRole('button', { name: 'Undo' })).toBeDisabled()
    byLog(/Back to where it was set up from/)
    byLog(/↳ Branch/)
    writeNote('What if')
    press('Set up from here')
    const { nodes } = (await savedReplay()).record
    byLog(/Back to where it was set up from/)
    byLog(/Back to the main line/)
    goTo(20)
    byLog(/Board set up from here/)
    press('Remove board')
    expect(question().getByText(/cards placed on it/)).toBeInTheDocument()
    answer('Remove')
    expect(position()).toMatch(new RegExp(`^Action ${n} of ${n},`))
    const after = await savedReplay()
    expect(after.record.nodes.slice(n)).toEqual([nodes[n], { ...nodes[n + 2], setUpFrom: n }])
    expect(after.notes).toEqual([{ node: n, text: 'What if' }])
    // The board left is as it was set up, so Undo still takes it back.
    goTo(20)
    byLog(/↳ Branch/)
    byLog(/Board set up from here/)
    press('Undo')
    expect((await savedReplay()).record.nodes).toHaveLength(n + 1)
    expect(active()).toHaveAccessibleName(/, 20 damage/)
  })

  it('a branch a board was set up from: the question says the board stays, and it does', async () => {
    const { n } = await inAGame(() => [19])
    byLog(/↳ Branch/)
    press('Set up from here')
    byLog(/Back to where it was set up from/)
    press('Play')
    press('Remove branch')
    expect(question().getByText(/board set up from it/)).toBeInTheDocument()
    answer('Remove')
    const { record } = await savedReplay()
    expect(record.nodes).toHaveLength(n + 1)
    expect(record.nodes[n].action.type).toBe('setUp')
    expect(record.nodes[n].setUpFrom).toBeUndefined()
    // It is reached from the start of the game, and can go too.
    goTo(1)
    byLog(/↳ Branch/)
    expect(active()).toHaveAccessibleName(/, 20 damage/)
    press('Remove board')
    answer('Remove')
    expect((await savedReplay()).record.nodes).toHaveLength(n)
  })
})

describe('the other branch, its goal and its note, once one before it is removed', () => {
  /** A branch of two changes at the start of your turn, action 22, and one of one change there with a goal and a note, which is left
   *  when the first is removed. Returns the Replay as saved then, and your Active on the branch left. */
  async function oneOfTwo() {
    const { n } = await inAGame((n) => [21, n, 21])
    goTo(22)
    byLogAt(/↳ Branch/, -1)
    writeNote('Kept')
    addGoal()
    const table = active()
      .getAttribute('aria-label')!
      .replace(/, tap: .*/, '')
    const { goals } = await savedReplay()
    goTo(22)
    byLogAt(/↳ Branch/, 0)
    press('Remove branch')
    answer('Remove')
    const left = await savedReplay()
    expect(left.record.nodes).toHaveLength(n + 1)
    expect(left.record.nodes[n].parent).toBe(21)
    expect(left.notes).toEqual([{ node: n, text: 'Kept' }])
    expect(left.goals).toEqual(goals.map((g) => ({ ...g, node: n })))
    return { left, table }
  }
  /** The Replay just opened is that one, and the log still leads to the branch. */
  async function expectKept({ left, table }: Awaited<ReturnType<typeof oneOfTwo>>) {
    await screen.findByRole('slider', { name: 'Action' })
    expect(await savedReplay()).toEqual(left)
    goTo(22)
    byLog(/↳ Branch/)
    expect(active().getAttribute('aria-label')).toContain(table)
    expect(screen.getByText('Kept')).toBeInTheDocument()
  }

  it('are there after a reload', async () => {
    const kept = await oneOfTwo()
    cleanup()
    await reloadReplay()
    await expectKept(kept)
    // Removed as well, its goal and its note go with it.
    press('Play')
    press('Remove branch')
    expect(question().getByText(/1 change by hand, 1 goal and 1 note/)).toBeInTheDocument()
    answer('Remove')
    expect(await savedReplay()).toMatchObject({ goals: [], notes: [] })
  })

  it('are there in an exported file', async () => {
    const kept = await oneOfTwo()
    const file = await exportReplay()
    forgetSaved()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await expectKept(kept)
  })

  it('are there from a share link', async () => {
    let body: ArrayBuffer | null = null
    const cards = fixtureFetch(cardsJson)
    vi.stubGlobal(
      'fetch',
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input)
        if (!url.startsWith('/api/share')) return cards(url)
        if (init?.method === 'POST') {
          body = init.body as ArrayBuffer
          return Response.json({ id: 'abcdefghijk', token: 'secret' }, { status: 201 })
        }
        return new Response(body)
      }),
    )
    const kept = await oneOfTwo()
    pickMenuItem('File', 'Share link…')
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Create link' }))
    await within(shareDialog()).findByRole('textbox', { name: 'Link' })
    cleanup()
    forgetSaved()
    openReplay('/s/abcdefghijk')
    await expectKept(kept)
  })
})

it('a finished Live import with its last branch removed is its own again', async () => {
  openReplay()
  const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
  const select = within(live).getByRole('combobox', { name: 'Sample' })
  const option = within(select).getByRole<HTMLOptionElement>('option', { name: /Festival Lead/ })
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
  fireEvent.click(await screen.findByRole('button', { name: 'Start' }))
  fireEvent.click(await screen.findByRole('button', { name: 'Finish' }))
  await finished()
  await reopenWithByHand((record) => hurt(record, [29]))
  await finished()
  goTo(30)
  byLog(/↳ Branch/)
  press('Play')
  writeNote('What if')
  expect((await savedSession()).added.record.nodes.at(-1).parent).toBe(29)
  press('Remove branch')
  answer('Remove')
  expect(position()).toMatch(/^Action 30 of/)
  const session = await savedSession()
  expect(session.added).toBeUndefined()
  expect(session.notes).toEqual([])
})
