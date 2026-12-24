// Setting up a board for a question (docs/adding-plays.md, "Set-up boards"), through the page and the
// real WASM solver: New, tap a place, pick its cards, ask for odds. The odds expected are counted by hand.
import { cleanup, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import {
  exportReplay,
  forgetSaved,
  goHome,
  openFile,
  openReplay,
  openSample,
  pickMenuItem,
  reloadReplay,
  savedReplay,
  shareDialog,
} from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})
beforeEach(() => {
  forgetSaved()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})
afterEach(() => vi.unstubAllGlobals())

const LIST = `Pokémon: 13
4 Riolu MEG 76
3 Mega Lucario ex MEG 77
4 Abra MEG 54
1 Kadabra MEG 55
1 Fezandipiti ex ASC 142

Trainer: 6
4 Lillie's Determination MEG 119
1 Hassel TWM 151
1 Boss's Orders MEG 114

Energy: 41
41 Fighting Energy MEE 14`

const press = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
const side = (player = 'You') => within(screen.getByRole('region', { name: player }))
const has = (name: RegExp, player = 'You') => side(player).queryAllByRole('button', { name }).length
const tap = (name: RegExp, player = 'You') =>
  fireEvent.click(side(player).getAllByRole('button', { name })[0])
const dialog = () => within(screen.getByRole('dialog'))
const pick = (...names: RegExp[]) => {
  for (const name of names) fireEvent.click(dialog().getAllByRole('button', { name })[0])
}
const close = () => press('Close')
/** Taps a place of yours and picks these cards there. */
const place = (at: RegExp, ...names: RegExp[]) => {
  tap(at)
  pick(...names)
  if (screen.queryByRole('dialog')) close()
}
const bar = () => document.querySelector('.by-hand-bar output')!.textContent

async function newBoard() {
  openReplay('/replay/new')
  const zone = within(await screen.findByRole('region', { name: 'Set up a board' }))
  fireEvent.change(zone.getByLabelText('Decklist'), { target: { value: LIST } })
  fireEvent.click(zone.getByRole('button', { name: 'Open' }))
  await screen.findByRole('slider', { name: 'Action' })
}

/** Riolu Active with an Energy, Abra Benched, Mega Lucario ex and Hassel in hand. */
async function aBoard() {
  await newBoard()
  place(/^Active Spot, tap/, /Riolu/)
  place(/^Active: Riolu/, /Fighting Energy/)
  place(/^Bench, tap/, /Abra/)
  place(/^Hand, tap/, /Mega Lucario ex/, /Hassel/)
}

function expectTheBoard() {
  expect(has(/^Active: Riolu, 1 Fighting Energy|^Active: Riolu, Fighting Energy/)).toBe(1)
  expect(has(/^Bench: Abra/)).toBe(1)
  expect(has(/^Mega Lucario ex/)).toBe(1)
  expect(has(/^Hassel/)).toBe(1)
}

const calculate = () => {
  press('Calculate')
  return within(screen.getByRole('dialog', { name: 'Calculate' }))
}
/** The odds of a card in hand this turn. */
async function odds(card: RegExp) {
  const sheet = calculate()
  const select = await sheet.findByRole('combobox', { name: 'Card or group' })
  const option = within(select).getByRole<HTMLOptionElement>('option', { name: card })
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.click(sheet.getByRole('button', { name: 'Find odds' }))
  const found = await sheet.findByText(/^\d+(\.\d+)?%$/, {}, { timeout: 20_000 })
  const text = found.textContent
  close()
  return text
}

describe('setting up a board', () => {
  it('starts with your deck, unknown prizes and the placeholder opponent, ready to place', async () => {
    await newBoard()
    expect(has(/^Prizes: 6 cards/)).toBe(1)
    expect(has(/^Deck: 54 cards/)).toBe(1)
    expect(has(/^Active: Opponent's Pokémon/, 'Opponent')).toBe(1)
    expect(bar()).toBe('By hand Set up: tap a place to put cards there')
    // Without your Active Pokémon there is nothing to ask yet.
    expect(calculate().getByText(/Place your Active Pokémon first/)).toBeInTheDocument()
  })

  it('a tapped place takes cards that go there, from what is left of the decklist', async () => {
    await newBoard()
    tap(/^Active Spot, tap/)
    expect(dialog().queryByRole('button', { name: /Fighting Energy/ })).toBeNull()
    pick(/Riolu/)
    // The spot holds one: the dialog closes.
    expect(screen.queryByRole('dialog')).toBeNull()
    // An evolved Pokémon, and what's attached.
    tap(/^Active: Riolu/)
    expect(dialog().queryByRole('button', { name: /Boss/ })).toBeNull()
    pick(/Mega Lucario ex/, /Fighting Energy/, /^40 × .*Fighting Energy/)
    close()
    expect(has(/^Active: Mega Lucario ex, 2 .*Energy, evolved from Riolu/)).toBe(1)
    // Several in the hand, and one taken back.
    tap(/^Hand, tap/)
    pick(/Hassel/, /^4 × Lillie/, /^3 × Lillie/)
    expect(dialog().queryAllByRole('button', { name: /Hassel/ })).toHaveLength(1)
    pick(/Hassel/)
    close()
    expect(has(/^Hassel/)).toBe(0)
    expect(has(/^Lillie/)).toBe(2)
    // No action each: it is all one placing.
    expect((await savedReplay()).record.nodes).toHaveLength(1)
  })

  it('a placed prize is one of the six, and can be taken back', async () => {
    await newBoard()
    place(/^Prizes/, /Boss/)
    expect(has(/^Prizes: 6 cards/)).toBe(1)
    expect(has(/^Deck: 54 cards/)).toBe(1)
    tap(/^Prizes/)
    expect(dialog().getByRole('button', { name: '5 × Unknown' })).toBeInTheDocument()
    pick(/^Boss/)
    expect(dialog().getByRole('button', { name: '6 × Unknown' })).toBeInTheDocument()
    // Fewer Prize cards left.
    pick(/Unknown/, /Unknown/)
    close()
    expect(has(/^Prizes: 4 cards/)).toBe(1)
    expect(has(/^Deck: 56 cards/)).toBe(1)
    tap(/^Prizes/)
    press('Add an unknown Prize card')
    close()
    expect(has(/^Prizes: 5 cards/)).toBe(1)
  })

  it('a Benched Pokémon can be made the Active one, or taken off with all that is on it', async () => {
    await aBoard()
    tap(/^Bench: Abra/)
    press('Make it Active')
    expect(has(/^Active: Abra/)).toBe(1)
    tap(/^Bench: Riolu/)
    press('Take it off the board')
    expect(has(/Riolu/)).toBe(0)
    expect(has(/^Deck: 51 cards/)).toBe(1)
  })

  it('the opponent’s side is filled from every Standard card', async () => {
    await newBoard()
    tap(/^Active: Opponent's Pokémon/, 'Opponent')
    fireEvent.change(dialog().getByRole('searchbox', { name: 'Card name' }), {
      target: { value: 'budew' },
    })
    pick(/^Budew/)
    expect(has(/^Active: Budew/, 'Opponent')).toBe(1)
    tap(/^Active: Budew/, 'Opponent')
    press('Take it off the board')
    expect(has(/^Active: Opponent's Pokémon/, 'Opponent')).toBe(1)
    // Cards of theirs nobody has seen.
    tap(/^Hand: 0 cards/, 'Opponent')
    press('Add an unknown card')
    press('Add an unknown card')
    close()
    expect(has(/^Hand: 2 cards/, 'Opponent')).toBe(1)
    // A place with nowhere to tap.
    press("Opponent's Lost Zone")
    fireEvent.change(dialog().getByRole('searchbox', { name: 'Card name' }), {
      target: { value: 'budew' },
    })
    pick(/^Budew/)
    close()
    expect(has(/^Lost Zone: 1 card/, 'Opponent')).toBe(1)
  })

  it('something added after it stops the placing until it is undone', async () => {
    await aBoard()
    press('Damage')
    tap(/^Active: Riolu/)
    expect(has(/^Active: Riolu, 10 damage/)).toBe(1)
    press('Place')
    expect(bar()).toMatch(/The placing can’t change after something was added/)
    press('Undo')
    press('Place')
    place(/^Bench: Abra/, /Kadabra/)
    expect(has(/^Bench: Kadabra/)).toBe(1)
    expect((await savedReplay()).record.nodes).toHaveLength(1)
  })
})

describe('a set-up board kept', () => {
  it('is there after a reload, and an export and import, and can still change', async () => {
    await aBoard()
    const { record } = await savedReplay()
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    expectTheBoard()
    const file = await exportReplay()
    forgetSaved()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await screen.findByRole('slider', { name: 'Action' })
    expect((await savedReplay()).record).toEqual(record)
    expectTheBoard()
    place(/^Bench: Abra/, /Kadabra/)
    expect(has(/^Bench: Kadabra/)).toBe(1)
  })

  it('opens from a share link', async () => {
    let body: ArrayBuffer | null = null
    const cards = fixtureFetch(cardsJson)
    const id = 'aBcDeFgHiJ'
    vi.stubGlobal(
      'fetch',
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input)
        if (url === '/api/share') {
          body = init!.body as ArrayBuffer
          return Response.json({ id, token: 'secret' }, { status: 201 })
        }
        if (url === `/api/share/${id}`) return new Response(body)
        return cards(url)
      }),
    )
    await aBoard()
    const { record } = await savedReplay()
    pickMenuItem('File', 'Share link…')
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Create link' }))
    await within(shareDialog()).findByRole('textbox', { name: 'Link' })
    cleanup()
    forgetSaved()
    openReplay(`/s/${id}`)
    await screen.findByRole('slider', { name: 'Action' })
    expectTheBoard()
    expect((await savedReplay()).record).toEqual(record)
  })
})

describe('odds on a set-up board', () => {
  it('names what the board does not say, and never answers it no', async () => {
    await aBoard()
    const sheet = calculate()
    const note = within(await sheet.findByRole('region', { name: 'Not known on this board' }))
    const said = note.getAllByRole('listitem').map((li) => li.textContent)
    for (const card of [
      /^Hassel: asks if/,
      /^Fezandipiti ex's Flip the Script: asks if/,
      // "During your next turn, this Pokémon can't use Accelerating Stab."
      /^Riolu's Accelerating Stab: would still have an effect if used last turn/,
    ])
      expect(said).toContainEqual(expect.stringMatching(card))
    expect(said).toHaveLength(3)
  })

  it('weigh the chance a card is prized until the prizes are placed', async () => {
    await newBoard()
    place(/^Active Spot, tap/, /Riolu/)
    place(/^Hand, tap/, /Lillie/)
    // Lillie's Determination: shuffle your hand into your deck, then draw 6 (8 with 6 Prize cards left).
    // The one Boss's Orders is one of the 58 cards not seen, 6 of them prized: 8/58, 13.8%.
    expect(await odds(/^Boss/)).toBe('14%')
    // Six known prizes, none of them it: 8 of the 52 cards in the deck, 15.4%.
    tap(/^Prizes/)
    for (let i = 0; i < 6; i++) pick(/^\d\d × .*Fighting Energy$/)
    close()
    const sheet = calculate()
    // The goal is asked again of the board as it is now.
    expect(await sheet.findByText('15%', {}, { timeout: 15_000 })).toBeInTheDocument()
  })
})

describe('set up from here', () => {
  const slider = () => screen.getByRole('slider', { name: 'Action' })
  const goTo = (action: number) => fireEvent.change(slider(), { target: { value: String(action) } })
  const log = () => {
    press('Log')
    return within(screen.getByRole('dialog', { name: 'Log' }))
  }
  /** What a player's side of the table says, but for what a tap would do there. */
  const table = (player: string) =>
    side(player)
      .getAllByRole('button')
      .map((b) => b.getAttribute('aria-label') ?? b.textContent)
      .map((name) => name!.replace(/, (tap|changed by).*/, ''))
      .filter((name) => !/^(Deck|Bench$|Active Spot)/.test(name))

  /** The sample Live game after the opponent's first attack: 10 damage on your Active. */
  async function inAGame() {
    openReplay()
    await openSample(/PTCG Live game/)
    goTo(20)
    press('By hand')
  }

  it('starts a board with that table, ready to rearrange, and the game is unchanged', async () => {
    await inAGame()
    const { record: game } = await savedReplay()
    const tables = [table('You'), table('Opponent')]
    press('Set up from here')
    expect([table('You'), table('Opponent')]).toEqual(tables)
    expect(has(/^Active: .*10 damage/)).toBe(1)
    expect(bar()).toMatch(/Set up: tap a place to put cards there/)
    const { record } = await savedReplay()
    const n = game.nodes.length
    expect(record.nodes.slice(0, n)).toEqual(game.nodes)
    expect(record.nodes).toHaveLength(n + 1)
    expect(record.nodes[n]).toMatchObject({ parent: null, setUpFrom: 19 })
    // Rearranged, it is still one placing.
    press('Your Lost Zone')
    pick(/Grass Energy/)
    close()
    expect((await savedReplay()).record.nodes).toHaveLength(n + 1)
    expect(has(/^Lost Zone: 1 card/)).toBe(1)
  })

  it('the log goes from the game to its board and back', async () => {
    await inAGame()
    press('Set up from here')
    expect(slider()).toHaveAttribute('max', '1')
    fireEvent.click(log().getByRole('button', { name: /Back to where it was set up from/ }))
    close()
    expect(slider()).toHaveAttribute('aria-valuetext', expect.stringMatching(/^Action 20 of/))
    fireEvent.click(log().getByRole('button', { name: /Board set up from here/ }))
    close()
    expect(slider()).toHaveAttribute('max', '1')
  })

  it('Undo takes the board back until something on it was rearranged', async () => {
    await inAGame()
    const { record: game } = await savedReplay()
    press('Set up from here')
    press('Undo')
    expect((await savedReplay()).record).toEqual(game)
    expect(slider()).toHaveAttribute('aria-valuetext', expect.stringMatching(/^Action 20 of/))
    press('Set up from here')
    press('Your Lost Zone')
    pick(/Grass Energy/)
    close()
    expect(screen.getByRole('button', { name: 'Undo' })).toBeDisabled()
    // A change by hand after it is undone as anywhere.
    press('Damage')
    tap(/^Active: /)
    expect(has(/^Active: .*20 damage/)).toBe(1)
    press('Undo')
    expect(has(/^Active: .*10 damage/)).toBe(1)
  })

  it('is there after a reload, where it can still change', async () => {
    await inAGame()
    press('Set up from here')
    const tables = [table('You'), table('Opponent')]
    await savedReplay()
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    // It opens where it was left: on the board, placing.
    expect(slider()).toHaveAttribute('max', '1')
    expect([table('You'), table('Opponent')]).toEqual(tables)
    expect(bar()).toMatch(/Set up: tap a place/)
    press('Your Lost Zone')
    pick(/Grass Energy/)
    close()
    expect(has(/^Lost Zone: 1 card/)).toBe(1)
  })

  it('has the odds of the same table set up from the decklist', async () => {
    await newBoard()
    place(/^Active Spot, tap/, /Riolu/)
    place(/^Hand, tap/, /Lillie/)
    press('Damage')
    tap(/^Active: Riolu/)
    press('Set up from here')
    expect(has(/^Active: Riolu, 10 damage/)).toBe(1)
    // 8 of the 58 cards not seen, as on the board it came from ("weigh the chance a card is prized").
    expect(await odds(/^Boss/)).toBe('14%')
  })
})
