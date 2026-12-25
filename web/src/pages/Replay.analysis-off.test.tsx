// The Calculate tab saying why it is off at a position, or what to check there, with a jump to the card or
// place behind it (docs/adding-plays.md, "When analysis is off"), through the page and the real WASM solver.
// The limits are the rulebook's: a Bench of 5, one Tool a Pokémon, 4 cards of a name in a deck.
import { fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver, type GameRecord, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import conditions from '../../../solver/tests/fixtures/engine-conditions.json?raw'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import cardsJson from '../../public/data/cards.json?raw'
import type { ReplayGoal } from '../replay/replay.ts'
import { forgetSaved, openReplay, openSample, savedReplay, seedReplay } from './replayTestPage.tsx'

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

const press = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
const side = (player = 'You') => within(screen.getByRole('region', { name: player }))
const tap = (name: RegExp, player = 'You') =>
  fireEvent.click(side(player).getAllByRole('button', { name })[0])
const dialog = () => within(screen.getByRole('dialog'))
const close = () => press('Close')
/** Picks a card by its name in a place's list. */
const search = (region: string, name: string) => {
  const box = within(dialog().getByRole('region', { name: region }))
  fireEvent.change(box.getByRole('searchbox', { name: 'Card name' }), { target: { value: name } })
  fireEvent.click(box.getAllByRole('button', { name: new RegExp(`^${name}`) })[0])
}

/** A board with no decklist and Riolu Active. */
async function board() {
  openReplay('/replay/new')
  const zone = within(await screen.findByRole('region', { name: 'Set up a board' }))
  fireEvent.click(zone.getByRole('button', { name: 'Open' }))
  await screen.findByRole('slider', { name: 'Action' })
  tap(/^Active Spot, tap/)
  search('Your card', 'Riolu')
  if (screen.queryByRole('dialog')) close()
}
const bench = (...names: string[]) => {
  for (const name of names) {
    tap(/^Bench, tap/)
    search('Your card', name)
    if (screen.queryByRole('dialog')) close()
  }
}
const calculate = () => {
  press('Calculate')
  return within(screen.getByRole('dialog', { name: 'Calculate' }))
}
/** What a list of the tab says, without its buttons, and the tab closed. */
async function said(list: string) {
  const items = within(await calculate().findByRole('region', { name: list }))
  const texts = items.getAllByRole('listitem').map((li) => li.firstChild!.textContent)
  close()
  return texts
}
const OFF = 'Why Calculate is off'
const CHECK = 'Check this position'
const jump = async (list: string, label: string) => {
  const items = within(await calculate().findByRole('region', { name: list }))
  fireEvent.click(items.getByRole('button', { name: label }))
  // The board is in sight again, with the place outlined and in focus.
  expect(screen.queryByRole('dialog')).toBeNull()
}
const pointedAt = () => (document.activeElement as HTMLElement).getAttribute('aria-label')

describe('why Calculate is off', () => {
  it('a Pokémon with no HP left, until its damage is taken off', async () => {
    await board()
    press('Damage')
    press('+100')
    tap(/^Active: Riolu/)
    expect(await said(OFF)).toEqual(['Your Riolu has no HP left: 100 damage on 80 HP.'])
    await jump(OFF, 'Show on the board')
    expect(pointedAt()).toMatch(/^Active: Riolu, 100 damage.*shown from Calculate/)
    // Damage is part of the placing: a minus amount takes it off.
    press('−50')
    tap(/^Active: Riolu/)
    tap(/^Active: Riolu/)
    const sheet = calculate()
    expect(await sheet.findByRole('button', { name: 'Find odds' })).toBeInTheDocument()
    expect(sheet.queryByRole('region', { name: OFF })).toBeNull()
  })

  it('a sixth Benched Pokémon', async () => {
    await board()
    bench('Abra', 'Abra', 'Abra', 'Budew', 'Budew')
    calculate()
    expect(screen.queryByRole('region', { name: OFF })).toBeNull()
    close()
    bench('Budew')
    expect(await said(OFF)).toEqual(['6 Pokémon on your Bench; only 5 fit.'])
    await jump(OFF, 'Show on the board')
    expect(pointedAt()).toMatch(/^Bench: Abra.*shown from Calculate/)
  })

  it('five copies of a card in the deck, which jumps to the deck when none is in sight', async () => {
    await board()
    tap(/^Deck/)
    for (let i = 0; i < 5; i++) search('Add a card', "Boss's Orders")
    close()
    expect(await said(OFF)).toEqual([
      "5 copies of Boss's Orders in your deck; a deck may have only 4.",
    ])
    await jump(OFF, 'Show on the board')
    expect(pointedAt()).toMatch(/^Deck: .*shown from Calculate/)
  })

  it('a turn player whose deck nobody gave', async () => {
    openReplay()
    await openSample(/Passive opponent/)
    // The passive opponent's turn, on an all-seeing record.
    fireEvent.change(screen.getByRole('slider', { name: 'Action' }), { target: { value: '15' } })
    expect(await said(OFF)).toEqual(["Player 2's deck isn’t known: Calculate needs the decklist."])
    await jump(OFF, 'Show on the board')
    expect(pointedAt()).toMatch(/^Deck: .*shown from Calculate/)
  })
})

describe('what to check at a position', () => {
  it('cards in your hand nobody named: the odds are still there', async () => {
    // An unknown Prize card put into the hand on your first turn, in a Replay from when a game could be
    // changed by hand.
    const game = JSON.parse(liveGame) as GameRecord
    const you = game.viewpoint as 0 | 1
    const start = game.nodes.findIndex(
      ({ action }) => action.type === 'startTurn' && action.player === you,
    )
    const [card] = solver.fold(game, start).players[you].prizes
    const record = solver.moveByHand(game, start, { from: 'card', card }, { zone: 'hand' })
    openReplay(`/replay/${seedReplay({ record, notes: [] }, undefined, record.nodes.length - 1)}`)
    await screen.findByRole('slider', { name: 'Action' })
    expect(await said(CHECK)).toEqual([
      '1 card in your hand isn’t named, so the odds don’t know what it is. Tap it on the board to name it.',
    ])
    expect(await calculate().findByRole('button', { name: 'Find odds' })).toBeInTheDocument()
    close()
    await jump(CHECK, 'Show on the board')
    expect(pointedAt()).toMatch(/^unknown card, shown from Calculate/)
  })
})

describe('once your turn has ended', () => {
  const game = JSON.parse(liveGame) as GameRecord
  const end = game.nodes.findIndex(
    ({ action }) => action.type === 'endTurn' && action.player === game.viewpoint,
  )
  const goal: ReplayGoal = {
    id: 0,
    node: end,
    rows: [[{ part: 'inPlay', key: 'group:pokemon', atLeast: 1, where: 'inPlay' }]],
    horizon: 'thisTurn',
    note: 'Was there a way?',
  }
  const goTo = async (action: number) =>
    fireEvent.change(await screen.findByRole('slider', { name: 'Action' }), {
      target: { value: String(action) },
    })

  it('a goal saved there is kept, and says why it has no odds, until you delete it', async () => {
    seedReplay({ record: game, notes: [], goals: [goal] })
    openReplay()
    await goTo(end + 1)
    const sheet = calculate()
    expect(sheet.getByText('Calculate works on your turns.')).toBeInTheDocument()
    const card = within(sheet.getByRole('article'))
    expect(card.getByText(/^No odds: /)).toHaveTextContent(
      'No odds: Calculate works on your turns, until they end.',
    )
    expect(card.getByRole('textbox')).toHaveValue('Was there a way?')
    expect(card.queryByRole('button', { name: 'Edit' })).toBeNull()
    expect(sheet.queryByRole('button', { name: /Find odds|Add a goal/ })).toBeNull()
    expect((await savedReplay()).goals).toEqual([goal])
    // It goes only when you delete it, asking first as it has a note.
    fireEvent.click(card.getByRole('button', { name: 'Delete' }))
    fireEvent.click(
      within(screen.getByRole('dialog', { name: 'Delete goal' })).getByRole('button', {
        name: 'Delete',
      }),
    )
    expect(sheet.queryByRole('article')).toBeNull()
    expect(sheet.getByText('Calculate works on your turns.')).toBeInTheDocument()
  })

  it('it stays off after a change by hand, and on an all-seeing record goes to the turn that ended', async () => {
    // Damage by hand after Pokémon Checkup, which follows the end of Player 1's turn.
    const game = JSON.parse(conditions) as GameRecord
    const pokemon = solver.fold(game, 18).players[0].active!.stack[0]
    const record = solver.addByHand(game, 18, [{ type: 'counters', pokemon, count: 1 }])
    seedReplay({ record, notes: [] }, undefined, record.nodes.length - 1)
    openReplay()
    await screen.findByRole('slider', { name: 'Action' })
    expect(document.querySelector('.caption')).toHaveTextContent(/By hand/)
    const sheet = calculate()
    expect(sheet.getByText('Calculate works on your turns.')).toBeInTheDocument()
    expect(sheet.queryByRole('button', { name: 'Find odds' })).toBeNull()
    fireEvent.click(sheet.getByRole('button', { name: /^Go to Player 1's turn \d+$/ }))
    expect(await sheet.findByRole('button', { name: 'Find odds' })).toBeInTheDocument()
  })
})
