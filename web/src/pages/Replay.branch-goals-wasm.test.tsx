// Goals on a branch kept in the Replay (docs/adding-plays.md, "Goals on a branch"), through the
// real WASM solver: the odds of a position after a change by hand, and the goal after a reload and
// an export and import. The changes by hand are from before they left games, in a Replay saved then. The fixture is the one of Replay.analysis-wasm.test.tsx, one action
// earlier: before your first deck search, so the prizes are unknown and the odds aren't whole.
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver, type GameRecord } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import afterFirstSearch from '../../../solver/tests/fixtures/solver-after-first-search.json?raw'
import changedByHand from './changes-by-hand.porylabs.json?raw'
import cardsJson from '../../public/data/cards.json?raw'
import {
  exportReplay,
  forgetSaved,
  goHome,
  openFile,
  openReplay,
  reloadReplay,
  savedReplay,
  seedReplay,
} from './replayTestPage.tsx'

let solver: Awaited<ReturnType<typeof loadSolver>>
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  solver = await loadSolver(bytes)
})

const GAME = JSON.parse(afterFirstSearch)
const END: number = GAME.nodes.length

beforeEach(() => {
  forgetSaved()
  seedReplay({ record: GAME, notes: [] })
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})
afterEach(() => vi.unstubAllGlobals())

const slow = { timeout: 10_000 }
const press = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
const slider = () => screen.findByRole('slider', { name: 'Action' })
const goTo = async (action: number) =>
  fireEvent.change(await slider(), { target: { value: String(action) } })
const sheet = () => screen.getByRole('dialog', { name: 'Calculate' })
const close = () => fireEvent.click(within(sheet()).getByRole('button', { name: 'Close' }))

function findOdds(card: string) {
  const select = within(sheet()).getByRole('combobox', { name: 'Card or group' })
  const option = within(select).getByRole('option', { name: card }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.click(within(sheet()).getByRole('button', { name: 'Find odds' }))
}

/** The only goal's odds, once its run is done. */
const odds = async () => {
  const cards = within(sheet()).getAllByRole('article')
  expect(cards).toHaveLength(1)
  return (await within(cards[0]).findByText(/^\d+(\.\d+)?%$/, {}, slow)).textContent
}

const log = (name: RegExp) => {
  press('Log')
  const entries = within(screen.getByRole('dialog', { name: 'Log' }))
  fireEvent.click(entries.getByRole('button', { name }))
  fireEvent.click(entries.getByRole('button', { name: 'Close' }))
}
const caption = () => document.querySelector('.caption')

/** The game with +10 damage on your Active by hand, one action before the end: a branch, which is shown. */
async function branch() {
  const game = GAME as GameRecord
  const pokemon = solver.fold(game, END - 2).players[0].active!.stack[0]
  const damage = { type: 'counters', pokemon, count: 1 } as const
  forgetSaved()
  seedReplay({ record: solver.addByHand(game, END - 2, [damage]), notes: [] })
  openReplay()
  await goTo(END - 1)
  log(/↳ Branch/)
  expect(caption()).toHaveTextContent(/By hand/)
}

describe('goals on a branch', () => {
  it('has the odds of its position, and is kept by a reload, an export and an import', async () => {
    await branch()
    // The game's own position first. Damage changes nothing for a card in hand.
    log(/Back to the main line/)
    await goTo(END - 1)
    press('Calculate')
    findOdds('Makuhita')
    const inGame = await odds()
    expect(inGame).not.toBe('100%')
    expect(inGame).not.toBe('0%')
    close()

    log(/↳ Branch/)
    press('Calculate')
    expect(within(sheet()).queryAllByRole('article')).toHaveLength(0)
    findOdds('Makuhita')
    expect(await odds()).toBe(inGame)
    // The game's goal is listed there, and leads back to the game.
    const others = within(sheet()).getByRole('region', { name: 'More goals in this Replay' })
    const link = within(others).getByRole('button')
    expect(link).toHaveTextContent("Player 1's turn 1: At least 1 Makuhita in hand")
    fireEvent.click(link)
    expect((await savedReplay()).goals.map((g) => g.node)).toEqual([END - 2, END])
    // From the game, the branch's goal is listed with its own turn.
    const back = within(sheet()).getByRole('region', { name: 'More goals in this Replay' })
    expect(within(back).getByRole('button')).toHaveTextContent(
      "Player 1's turn 1: At least 1 Makuhita in hand",
    )
    fireEvent.click(within(back).getByRole('button'))
    expect(document.querySelector('.caption')).toHaveTextContent(/By hand/)
    const saved = await savedReplay()

    // A reload opens where it was left, on the branch, and asks its goal again.
    cleanup()
    await reloadReplay()
    await slider()
    press('Calculate')
    expect(await odds()).toBe(inGame)
    close()

    const file = await exportReplay()
    forgetSaved()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await slider()
    const goals = (r: typeof saved) => r.goals.map(({ id: _id, ...goal }) => goal)
    await waitFor(async () => expect(goals(await savedReplay())).toEqual(goals(saved)))
    await goTo(END - 1)
    log(/↳ Branch/)
    press('Calculate')
    expect(await odds()).toBe(inGame)
  }, 60_000)

  it('goes with the change by hand it was asked after', async () => {
    await branch()
    press('Calculate')
    findOdds('Fighting Gong')
    close()
    expect((await savedReplay()).goals).toHaveLength(1)
    press('Play')
    press('Undo')
    expect((await savedReplay()).goals).toEqual([])
  })

  it('a file saved with changes by hand, on the main line and on a branch, opens with its goals and odds', async () => {
    // The game's own odds one action before its end and at it: damage changes neither.
    openReplay()
    const inGame: (string | null)[] = []
    for (const action of [END, END - 1]) {
      await goTo(action)
      press('Calculate')
      findOdds('Makuhita')
      inGame.push(await odds())
      close()
    }
    cleanup()
    forgetSaved()
    openReplay('/')
    await screen.findByRole('button', { name: 'Open a file' })
    openFile({ fileName: 'changed.porylabs.json', text: changedByHand })
    await slider()
    const { record, notes, goals } = JSON.parse(changedByHand)
    const saved = await savedReplay()
    expect(saved.record).toEqual(record)
    expect(saved.notes).toEqual(notes)
    expect(saved.goals).toMatchObject(goals)
    expect(screen.queryByRole('button', { name: 'By hand' })).toBeNull()

    await goTo(END + 1)
    expect(caption()).toHaveTextContent(/^By hand 1 damage counter added to /)
    press('Calculate')
    expect(await odds()).toBe(inGame[0])
    close()
    await goTo(END - 1)
    log(/↳ Branch/)
    expect(caption()).toHaveTextContent(/^By hand 1 damage counter added to /)
    expect(screen.getByText('What if')).toBeInTheDocument()
    press('Calculate')
    expect(await odds()).toBe(inGame[1])
    close()
    // The branch was made last: Undo takes it back, and then the one past the end of the game.
    press('Play')
    press('Undo')
    fireEvent.keyDown(window, { key: 'End' })
    press('Undo')
    expect((await savedReplay()).record).toEqual(GAME)
  }, 60_000)
})
