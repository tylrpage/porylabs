// Setting up a board for a question (docs/adding-plays.md, "Set-up boards"), through the page and the
// real WASM solver: New, tap a place, pick its cards, ask for odds. The odds expected are counted by hand.
import { cleanup, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import keptV4 from '../replay/fixtures/replay-v4.porylabs.json?raw'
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
  writeNote,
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

/** With two cards that ask which one it was. */
const ASKING = LIST.replace('41 Fighting', '38 Fighting').replace(
  '1 Hassel TWM 151',
  `1 Hassel TWM 151
1 Crobat SFA 29
1 Team Rocket's Archer ASC 201
1 Janine's Secret Art PRE 112`,
)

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
/** Something played on the board: the end of your turn. */
const endTurn = () => {
  press('Play')
  fireEvent.click(
    within(screen.getByRole('region', { name: 'Play' })).getByRole('button', { name: 'End turn' }),
  )
  expect(position()).not.toMatch(/^Action [01] of/)
}
const position = () => screen.getByRole('slider', { name: 'Action' }).getAttribute('aria-valuetext')
/** The question before a board something was played on changes. */
const question = () => within(screen.getByRole('dialog', { name: 'Change this board?' }))
const answer = (name: string) => fireEvent.click(question().getByRole('button', { name }))
const YES = 'Change the board'
const bar = () => document.querySelector('.by-hand-bar output')!.textContent

async function newBoard(list = LIST) {
  openReplay('/replay/new')
  const zone = within(await screen.findByRole('region', { name: 'Set up a board' }))
  fireEvent.change(zone.getByLabelText('Decklist'), { target: { value: list } })
  fireEvent.click(zone.getByRole('button', { name: 'Open' }))
  await screen.findByRole('slider', { name: 'Action' })
}

const dropdown = (name: string) => screen.getByRole<HTMLSelectElement>('combobox', { name })
const stated = (name: string) => dropdown(name).selectedOptions[0].textContent
/** Picks an option of one of the board's two dropdowns. */
const state = (name: string, option: string) => {
  const options = within(dropdown(name))
  const { value } = options.getByRole<HTMLOptionElement>('option', { name: option })
  fireEvent.change(dropdown(name), { target: { value } })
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
  expect(has(/^Active: Riolu,.* Fighting Energy/)).toBe(1)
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

  it('By hand closed and opened again is ready to place, after something was played too', async () => {
    await newBoard('')
    press('By hand')
    press('By hand')
    expect(bar()).toBe('By hand Set up: tap a place to put cards there')
    tap(/^Deck/)
    expect(dialog().getByLabelText('Cards in it')).toBeInTheDocument()
    close()
    tap(/^Active Spot, tap/)
    fireEvent.change(dialog().getByRole('searchbox', { name: 'Card name' }), {
      target: { value: 'riolu' },
    })
    pick(/^Riolu/)
    endTurn()
    press('By hand')
    expect(position()).toMatch(/^Action 1 of/)
    expect(bar()).toBe('By hand Set up: tap a place to put cards there')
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
    // Nothing in Standard uses the Lost Zone.
    expect(screen.queryByRole('button', { name: /Lost Zone/ })).toBeNull()
    tap(/^Discard pile/, 'Opponent')
    fireEvent.change(dialog().getByRole('searchbox', { name: 'Card name' }), {
      target: { value: 'budew' },
    })
    pick(/^Budew/)
    close()
    expect(has(/^Discard pile: 1 card/, 'Opponent')).toBe(1)
  })

  it('damage and Special Conditions are part of the placing, on the placeholder Pokémon too', async () => {
    await aBoard()
    for (const player of ['You', 'Opponent']) {
      press('Damage')
      tap(/^Active: /, player)
      press('+50')
      tap(/^Active: /, player)
      press('−10')
      tap(/^Active: /, player)
      expect(has(/^Active: .*50 damage/, player)).toBe(1)
      press('Conditions')
      tap(/^Active: /, player)
      press('Asleep')
      press('Poisoned')
      press('Confused')
      expect(has(/^Active: .*Confused, Poisoned/, player)).toBe(1)
      expect(screen.getByRole('button', { name: 'Undo' })).toBeDisabled()
    }
    // Placing goes on, and what was put on them stays.
    press('Place')
    place(/^Bench: Abra/, /Kadabra/)
    expect(has(/^Bench: Kadabra/)).toBe(1)
    for (const player of ['You', 'Opponent'])
      expect(has(/^Active: .*50 damage.*Confused, Poisoned/, player)).toBe(1)
    expect((await savedReplay()).record.nodes).toHaveLength(1)
    // A real Pokémon in the placeholder's place starts with neither.
    tap(/^Active: Opponent's Pokémon/, 'Opponent')
    fireEvent.change(dialog().getByRole('searchbox', { name: 'Card name' }), {
      target: { value: 'budew' },
    })
    pick(/^Budew/)
    expect(has(/^Active: Budew/, 'Opponent')).toBe(1)
    expect(has(/^Active: .*(damage|Confused|Poisoned)/, 'Opponent')).toBe(0)
    // On the Bench yours keeps its damage only.
    tap(/^Bench: Kadabra/)
    press('Make it Active')
    expect(has(/^Bench: Riolu.*50 damage/)).toBe(1)
    expect(has(/Confused|Poisoned/)).toBe(0)
  })

  it('damage on a Pokémon with none to take off says so, and the placing goes on', async () => {
    await aBoard()
    press('Damage')
    press('−10')
    tap(/^Active: Riolu/)
    expect(bar()).toBe('By hand Riolu has no damage to take off')
    press('Place')
    expect(bar()).toBe('By hand Set up: tap a place to put cards there')
  })
})

describe('changing a board something was played on', () => {
  const nodes = async () => (await savedReplay()).record.nodes
  const byLog = (name: RegExp) => {
    press('Log')
    fireEvent.click(dialog().getByRole('button', { name }))
    close()
  }
  const goTo = (action: number) =>
    fireEvent.change(screen.getByRole('slider', { name: 'Action' }), {
      target: { value: String(action) },
    })

  /** The board with a goal and a note, and your turn ended on it twice, on a branch each: the first with a
   *  note and a board set up from it. By hand is open. */
  async function playedTwice() {
    await aBoard()
    writeNote('On the board')
    expect(await odds(/^Boss/)).toMatch(/%$/)
    endTurn()
    writeNote('After it')
    press('Set up from here')
    byLog(/Back to where it was set up from/)
    goTo(1)
    endTurn()
    press('By hand')
    const saved = await savedReplay()
    expect(saved.record.nodes.filter((n) => n.startsPlay)).toHaveLength(2)
    return saved
  }

  it('asks first: Cancel changes nothing, and looking deletes nothing', async () => {
    const saved = await playedTwice()
    tap(/^Bench: Abra/)
    pick(/Kadabra/)
    expect(question().getByText(/2 plays and 1 note/)).toBeInTheDocument()
    expect(question().getByText(/stays, the board set up from it too/)).toBeInTheDocument()
    answer('Cancel')
    close()
    expect(has(/^Bench: Abra/)).toBe(1)
    expect(await savedReplay()).toEqual(saved)
  })

  it('then takes off all that was played on it, and the board keeps its own goal and note', async () => {
    const saved = await playedTwice()
    tap(/^Bench: Abra/)
    pick(/Kadabra/)
    answer(YES)
    close()
    expect(has(/^Bench: Kadabra/)).toBe(1)
    expect(position()).toMatch(/^Action 1 of 1,/)
    const after = await savedReplay()
    expect(after.goals).toEqual(saved.goals)
    expect(after.notes).toEqual([{ node: 0, text: 'On the board' }])
    // The board set up from a position that went stays, and doesn't say from where any more.
    const other = saved.record.nodes.find((n) => n.setUpFrom !== undefined)!
    const { setUpFrom: _from, ...rest } = other
    expect(after.record.nodes).toHaveLength(2)
    expect(after.record.nodes[1]).toEqual(rest)
    // Its goal is asked again, of the board as it is now.
    const sheet = calculate()
    expect(await sheet.findByText(/^\d+(\.\d+)?%$/, {}, { timeout: 20_000 })).toBeInTheDocument()
    close()
    // The next change doesn't ask: nothing is played on it any more.
    place(/^Active: Riolu/, /Mega Lucario ex/)
    expect(has(/^Active: Mega Lucario ex/)).toBe(1)
    expect(await nodes()).toHaveLength(2)
  })

  it.each([
    [
      'moving a card',
      () => {
        press('Move')
        tap(/^Hassel/)
        tap(/^Discard pile/)
      },
      () => has(/^Discard pile: 1 card/),
    ],
    [
      'damage',
      () => {
        press('Damage')
        tap(/^Active: Riolu/)
      },
      () => has(/^Active: Riolu, 10 damage/),
    ],
    [
      'a Special Condition',
      () => {
        press('Conditions')
        press('Asleep')
      },
      () => has(/^Active: .*Asleep/, 'Opponent'),
    ],
    [
      'what already happened',
      () => state('Supporter already played', 'Yes'),
      () => Number(stated('Supporter already played') === 'Yes'),
    ],
    [
      'whose turn it is',
      () => state('Whose turn', 'Opponent’s turn'),
      () => Number(stated('Whose turn') === 'Opponent’s turn'),
    ],
  ])('%s asks too, and is there after a yes', async (_, change, done) => {
    await aBoard()
    endTurn()
    press('By hand')
    change()
    expect(question().getByText(/What goes with it: 1 play\./)).toBeInTheDocument()
    answer('Cancel')
    expect(done()).toBe(0)
    expect((await nodes()).length).toBeGreaterThan(1)
    // A tool stays picked, and so does the card picked up.
    if (_ === 'moving a card') tap(/^Discard pile/)
    else if (_ === 'a Special Condition') press('Asleep')
    else if (_ === 'damage') tap(/^Active: Riolu/)
    else change()
    answer(YES)
    expect(done()).toBe(1)
    expect(await nodes()).toHaveLength(1)
  })

  it('a change the table can’t hold is refused without a question', async () => {
    await aBoard()
    endTurn()
    press('By hand')
    press('Move')
    tap(/^Hassel/)
    tap(/^Prizes/)
    expect(bar()).toBe('By hand a player has at most 6 Prize cards')
    expect(screen.queryByRole('dialog')).toBeNull()
  })
})

describe('what already happened', () => {
  const FACTS = ['Supporter already played', 'Knocked Out last turn']

  it('is No until stated, and a card is picked from the discard pile', async () => {
    await newBoard()
    expect(FACTS.map(stated)).toEqual(['No', 'No'])
    state(FACTS[0], 'Yes')
    expect(FACTS.map(stated)).toEqual(['Yes', 'No'])
    // Nothing to pick yet.
    state(FACTS[1], 'Yes, this card…')
    expect(dialog().getByText(/No Pokémon is in your discard pile/)).toBeInTheDocument()
    close()
    expect(FACTS.map(stated)).toEqual(['Yes', 'No'])
    place(/^Discard/, /Hassel/, /Riolu/, /Fighting Energy/)
    // Only a Supporter was played, and only a Pokémon Knocked Out.
    const offered = () =>
      dialog()
        .getAllByRole('button')
        .map((b) => b.getAttribute('aria-label'))
        .filter((name) => name !== 'Close')
    state(FACTS[0], 'Yes, this card…')
    expect(offered()).toEqual(['Hassel'])
    pick(/Hassel/)
    state(FACTS[1], 'Yes, this card…')
    expect(offered()).toEqual(['Riolu'])
    pick(/Riolu/)
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(FACTS.map(stated)).toEqual(['Yes, Hassel', 'Yes, Riolu'])
    // Part of the one placing, and in the log.
    expect((await savedReplay()).record.nodes).toHaveLength(1)
    press('Log')
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(log).toHaveTextContent('Supporter already played: Hassel')
    expect(log).toHaveTextContent('Knocked Out last turn: Riolu')
    close()
    // Kept over a reload; the card taken back leaves a plain Yes.
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    expect(FACTS.map(stated)).toEqual(['Yes, Hassel', 'Yes, Riolu'])
    place(/^Discard/, /^Hassel/)
    expect(FACTS.map(stated)).toEqual(['Yes', 'Yes, Riolu'])
    state(FACTS[1], 'No')
    expect(FACTS.map(stated)).toEqual(['Yes', 'No'])
  })

  it('is shown after the board too while By hand is open, and changes on the board only', async () => {
    await aBoard()
    state(FACTS[0], 'Yes')
    endTurn()
    press('By hand')
    for (const fact of FACTS) expect(dropdown(fact)).toBeEnabled()
    fireEvent.keyDown(window, { key: 'End' })
    for (const fact of FACTS) expect(dropdown(fact)).toBeDisabled()
    expect(FACTS.map(stated)).toEqual(['Yes', 'No'])
  })
})

describe('your first turn', () => {
  const box = () =>
    screen.getByRole<HTMLInputElement>('checkbox', { name: 'This is my first turn' })
  const going = () => screen.queryByRole('combobox', { name: 'Going' })
  const knockedOut = () => screen.queryByRole('combobox', { name: 'Knocked Out last turn' })
  const goFirst = () => {
    fireEvent.click(box())
    state('Going', 'Going first')
  }
  const log = () => {
    press('Log')
    const text = screen.getByRole('dialog', { name: 'Log' }).textContent
    close()
    return text
  }
  const slider = () => screen.getByRole('slider', { name: 'Action' })

  it('is off to start, then going second, and shows as your turn 1', async () => {
    await newBoard()
    expect(box()).not.toBeChecked()
    expect(going()).toBeNull()
    expect(log()).toContain('Your turn 2')
    fireEvent.click(box())
    expect(stated('Going')).toBe('Going second')
    expect(log()).toContain('Your turn 1')
    expect(log()).toContain('First turn: going second')
    state('Going', 'Going first')
    expect(log()).toContain('Your turn 1')
    expect(log()).toContain('First turn: going first')
    expect((await savedReplay()).record.nodes).toHaveLength(1)
    fireEvent.click(box())
    expect(going()).toBeNull()
    expect(log()).toContain('Your turn 2')
    expect(log()).not.toContain('First turn')
  })

  it('going first asks nothing about last turn, and names nothing as not known for it', async () => {
    await aBoard()
    state('Knocked Out last turn', 'Yes')
    fireEvent.click(box())
    // Going second the opponent had a turn.
    expect(stated('Knocked Out last turn')).toBe('Yes')
    state('Going', 'Going first')
    expect(knockedOut()).toBeNull()
    expect(dropdown('Supporter already played')).toBeEnabled()
    expect(log()).not.toContain('Knocked Out last turn')
    calculate()
    expect(screen.queryByRole('region', { name: 'Not known on this board' })).toBeNull()
    close()
    state('Going', 'Going second')
    expect(stated('Knocked Out last turn')).toBe('No')
  })

  it('is kept over a reload, while a board set up from it is a later turn', async () => {
    await aBoard()
    goFirst()
    await savedReplay()
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    expect(box()).toBeChecked()
    expect(stated('Going')).toBe('Going first')
    endTurn()
    press('Set up from here')
    expect(slider()).toHaveAttribute('max', '1')
    expect(box()).not.toBeChecked()
    expect(log()).toContain('Your turn 2')
  })

  it('has its odds: no Supporter going first, and one going second', async () => {
    await newBoard()
    place(/^Active Spot, tap/, /Riolu/)
    place(/^Hand, tap/, /Lillie/)
    goFirst()
    expect(await odds(/^Boss/)).toBe('0%')
    state('Going', 'Going second')
    // As on a later turn: 8 of the 58 cards not seen ("weigh the chance a card is prized").
    const sheet = calculate()
    expect(await sheet.findByText('14%', {}, { timeout: 15_000 })).toBeInTheDocument()
  })
})

describe('with no decklist', () => {
  const search = (region: string, name: string) => {
    const box = within(dialog().getByRole('region', { name: region }))
    fireEvent.change(box.getByRole('searchbox', { name: 'Card name' }), { target: { value: name } })
    fireEvent.click(box.getAllByRole('button', { name: new RegExp(`^${name}`) })[0])
  }
  const size = (cards: number) =>
    fireEvent.change(dialog().getByLabelText('Cards in it'), { target: { value: `${cards}` } })
  /** Riolu Active and Lillie's Determination in hand, 20 cards in the deck, 3 of them Boss's Orders. */
  async function typedBoard() {
    await newBoard('')
    tap(/^Active Spot, tap/)
    search('Your card', 'Riolu')
    tap(/^Hand, tap/)
    search('Your card', "Lillie's Determination")
    close()
    tap(/^Deck/)
    // Again: the search stays as typed.
    for (let i = 0; i < 3; i++) search('Add a card', "Boss's Orders")
    size(20)
  }

  it('the deck holds what is typed into it, the rest blank cards', async () => {
    await newBoard('')
    expect(has(/^Prizes: 6 cards/)).toBe(1)
    tap(/^Deck/)
    expect(dialog().getByText(/^0 named, 54 blank/)).toBeInTheDocument()
    size(2)
    search('Add a card', "Boss's Orders")
    expect(dialog().getByText(/^1 named, 1 blank/)).toBeInTheDocument()
    // Never fewer than the cards named, and a card more than fits makes it larger.
    size(0)
    expect(dialog().getByText(/^1 named, 1 blank/)).toBeInTheDocument()
    size(1)
    search('Add a card', 'Riolu')
    expect(dialog().getByText(/^2 named, 0 blank/)).toBeInTheDocument()
    fireEvent.click(dialog().getAllByRole('button', { name: /^Boss/ })[0])
    expect(dialog().getByText(/^1 named, 1 blank/)).toBeInTheDocument()
    close()
    expect(has(/^Deck: 2 cards/)).toBe(1)
    // Placing a card takes none out of it.
    tap(/^Hand, tap/)
    search('Your card', 'Riolu')
    press('Add a blank card')
    close()
    expect(has(/^Deck: 2 cards/)).toBe(1)
    expect(has(/^Blank card/)).toBe(1)
    // Its prizes are unknown ones.
    tap(/^Prizes/)
    expect(dialog().getByRole('button', { name: '6 × Unknown' })).toBeInTheDocument()
    pick(/Unknown/)
    press('Add an unknown Prize card')
    expect(dialog().getByRole('button', { name: '6 × Unknown' })).toBeInTheDocument()
    close()
    expect((await savedReplay()).record.nodes).toHaveLength(1)
  })

  it('comes to 60 cards with your cards on the board, until you set how many are in it', async () => {
    await newBoard('')
    expect(has(/^Deck: 54 cards/)).toBe(1)
    tap(/^Active Spot, tap/)
    search('Your card', 'Riolu')
    tap(/^Hand, tap/)
    search('Your card', "Lillie's Determination")
    press('Add a blank card')
    close()
    expect(has(/^Deck: 51 cards/)).toBe(1)
    // The opponent's are theirs.
    tap(/^Hand/, 'Opponent')
    press('Add an unknown card')
    close()
    expect(has(/^Deck: 51 cards/)).toBe(1)
    tap(/^Deck/)
    search('Add a card', "Boss's Orders")
    expect(dialog().getByText(/^1 named, 50 blank.*it comes to 60 cards/)).toBeInTheDocument()
    close()
    // Taken off, a card is a blank one again.
    tap(/^Blank card/)
    pick(/Blank card/)
    close()
    expect(has(/^Deck: 52 cards/)).toBe(1)
    tap(/^Deck/)
    size(30)
    expect(dialog().getByText(/^1 named, 29 blank/)).not.toHaveTextContent(/60 cards/)
    close()
    tap(/^Lillie/)
    press('Add a blank card')
    close()
    expect(has(/^Deck: 30 cards/)).toBe(1)
  })

  it('has the closed form’s odds, and says no card of the deck counts as prized', async () => {
    await typedBoard()
    expect(dialog().getByText(/^3 named, 17 blank/)).toBeInTheDocument()
    close()
    const sheet = calculate()
    expect(sheet.getByText(/^Your deck has 20 cards: 3 named, the rest blank/)).toHaveTextContent(
      'The odds count none of the cards you put in your deck as prized.',
    )
    close()
    // With 6 Prize cards Lillie's Determination draws 8 of the 20: 1 − (12 × 11 × 10) / (20 × 19 × 18).
    expect(await odds(/^Boss/)).toBe('81%')
    expect(calculate().queryByText(/Unsupported cards \(treated as blank\)/)).toBeNull()
  })

  it('is there after a reload, can be typed after a play, and beside another board', async () => {
    await typedBoard()
    close()
    await savedReplay()
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    tap(/^Deck/)
    expect(dialog().getByLabelText('Cards in it')).toHaveValue(20)
    close()
    endTurn()
    press('By hand')
    tap(/^Deck/)
    size(21)
    answer(YES)
    expect(dialog().getByLabelText('Cards in it')).toHaveValue(21)
    close()
    expect((await savedReplay()).record.nodes).toHaveLength(1)
    endTurn()
    press('By hand')
    press('Set up from here')
    expect(has(/^Deck: 21 cards/)).toBe(1)
    expect(await odds(/^Boss/)).toBe('78%')
    // The second board's deck is its own: 12 cards with a Makuhita too, the first still as it was.
    tap(/^Deck/)
    search('Add a card', 'Makuhita')
    size(12)
    close()
    expect(has(/^Deck: 12 cards/)).toBe(1)
    // The goal there is asked again: 8 of the 12 are drawn, 1 − 9 / 495.
    expect(
      await calculate().findByText('98%', { selector: '.goal-odds' }, { timeout: 20_000 }),
    ).toBeInTheDocument()
    close()
    press('Log')
    fireEvent.click(
      dialog().getByRole('button', {
        name: /Back to where it was set up from/,
      }),
    )
    if (screen.queryByRole('dialog')) close()
    expect(has(/^Deck: 21 cards/)).toBe(1)
    // Its goals name its own cards.
    const names = within(await calculate().findByRole('combobox', { name: 'Card or group' }))
    expect(names.getByRole('option', { name: /^Boss/ })).toBeInTheDocument()
    expect(names.queryByRole('option', { name: /^Makuhita/ })).toBeNull()
  })

  it('opens a file saved before each board had its own deck, with the same odds, to change', async () => {
    openReplay('/')
    await screen.findByRole('button', { name: 'Open a file' })
    openFile({ fileName: 'kept.json', text: keptV4 })
    await screen.findByRole('slider', { name: 'Action' })
    expect(has(/^Deck: 20 cards/)).toBe(1)
    // Its goal, kept with it.
    expect(
      await calculate().findByText('81%', { selector: '.goal-odds' }, { timeout: 20_000 }),
    ).toBeInTheDocument()
    close()
    // It keeps the size it has, whatever is placed.
    tap(/^Lillie/)
    press('Add a blank card')
    close()
    expect(has(/^Deck: 20 cards/)).toBe(1)
    tap(/^Deck/)
    size(30)
    expect(dialog().getByLabelText('Cards in it')).toHaveValue(30)
  })
})

describe('a set-up board kept', () => {
  /** 10 damage and Poisoned on both Active Pokémon, the opponent's placeholder too. */
  const hurtBoth = () => {
    for (const player of ['You', 'Opponent']) {
      press('Damage')
      tap(/^Active: /, player)
      press('Conditions')
      tap(/^Active: /, player)
      press('Poisoned')
    }
    press('Place')
  }
  const expectHurt = () => {
    for (const player of ['You', 'Opponent'])
      expect(has(/^Active: .*10 damage.*Poisoned/, player)).toBe(1)
  }

  it('is there after a reload, and an export and import, and can still change', async () => {
    await aBoard()
    fireEvent.click(screen.getByRole('checkbox', { name: 'This is my first turn' }))
    hurtBoth()
    const { record } = await savedReplay()
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    expectTheBoard()
    expectHurt()
    const file = await exportReplay()
    forgetSaved()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await screen.findByRole('slider', { name: 'Action' })
    expect((await savedReplay()).record).toEqual(record)
    expectTheBoard()
    expectHurt()
    expect(stated('Going')).toBe('Going second')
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
    fireEvent.click(screen.getByRole('checkbox', { name: 'This is my first turn' }))
    hurtBoth()
    const { record } = await savedReplay()
    pickMenuItem('File', 'Share link…')
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Create link' }))
    await within(shareDialog()).findByRole('textbox', { name: 'Link' })
    cleanup()
    forgetSaved()
    openReplay(`/s/${id}`)
    await screen.findByRole('slider', { name: 'Action' })
    expectTheBoard()
    expectHurt()
    expect(stated('Going')).toBe('Going second')
    expect((await savedReplay()).record).toEqual(record)
  })
})

describe('odds on a set-up board', () => {
  /** The cards' texts named on the Calculate tab. */
  const named = async () => {
    const sheet = calculate()
    const note = within(await sheet.findByRole('region', { name: 'Not known on this board' }))
    const said = note.getAllByRole('listitem').map((li) => li.textContent)
    close()
    return said
  }

  it('names what the board does not say, and never answers it no', async () => {
    await aBoard()
    // "During your next turn, this Pokémon can't use Accelerating Stab." Hassel and Fezandipiti ex ask if one
    // was Knocked Out, which the board says.
    expect(await named()).toEqual([
      expect.stringMatching(
        /^Riolu's Accelerating Stab: would still have an effect if used last turn/,
      ),
    ])
  })

  it('a card that asks which one is named on a plain Yes, with how to say it', async () => {
    await newBoard(ASKING)
    place(/^Active Spot, tap/, /Abra/)
    place(/^Discard/, /Janine/, /Riolu/)
    state('Supporter already played', 'Yes')
    state('Knocked Out last turn', 'Yes')
    const which = (said: string[]) => said.filter((text) => text.includes('asks which'))
    expect(which(await named()).sort()).toEqual([
      expect.stringMatching(
        /^Crobat's Shadowy Envoy: asks which Supporter.*Pick the card under “Supporter already played”/,
      ),
      expect.stringMatching(
        /^Team Rocket's Archer: asks which Pokémon.*Pick the card under “Knocked Out last turn”/,
      ),
    ])
    state('Supporter already played', 'Yes, this card…')
    pick(/Janine/)
    state('Knocked Out last turn', 'Yes, this card…')
    pick(/Riolu/)
    // Nothing is left to name.
    calculate()
    expect(screen.queryByRole('region', { name: 'Not known on this board' })).toBeNull()
  })

  it('count on no Supporter once one was played', async () => {
    await newBoard()
    place(/^Active Spot, tap/, /Riolu/)
    place(/^Hand, tap/, /Lillie/)
    state('Supporter already played', 'Yes')
    expect(await odds(/^Boss/)).toBe('0%')
  })

  it('count on a card that asks for a Knock Out once one is stated', async () => {
    await newBoard()
    place(/^Active Spot, tap/, /Riolu/)
    place(/^Bench, tap/, /Fezandipiti ex/)
    expect(await odds(/^Boss/)).toBe('0%')
    // A Supporter it draws can't be played.
    state('Supporter already played', 'Yes')
    state('Knocked Out last turn', 'Yes')
    // Flip the Script draws 3 cards: the one Boss's Orders is one of the 58 cards not seen, 3/58.
    const sheet = calculate()
    expect(await sheet.findByText('5%', {}, { timeout: 15_000 })).toBeInTheDocument()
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

  /** The cards in your discard pile. */
  const discard = () =>
    Number(
      side('You')
        .getByRole('button', { name: /^Discard pile/ })
        .getAttribute('aria-label')!
        .match(/\d+/)?.[0] ?? 0,
    )

  /** The sample Live game after the opponent's first attack: 10 damage on your Active. */
  async function inAGame() {
    openReplay()
    await openSample(/PTCG Live game/)
    goTo(20)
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
    const discarded = discard()
    tap(/^Discard pile/)
    pick(/Grass Energy/)
    close()
    expect((await savedReplay()).record.nodes).toHaveLength(n + 1)
    expect(discard()).toBe(discarded + 1)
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
    tap(/^Discard pile/)
    pick(/Grass Energy/)
    close()
    expect(screen.getByRole('button', { name: 'Undo' })).toBeDisabled()
    // More damage is part of the placing too.
    press('Damage')
    tap(/^Active: /)
    expect(has(/^Active: .*20 damage/)).toBe(1)
    expect(screen.getByRole('button', { name: 'Undo' })).toBeDisabled()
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
    const discarded = discard()
    tap(/^Discard pile/)
    pick(/Grass Energy/)
    close()
    expect(discard()).toBe(discarded + 1)
  })

  it('has the odds of the same table set up from the decklist', async () => {
    await newBoard()
    place(/^Active Spot, tap/, /Riolu/)
    place(/^Hand, tap/, /Lillie/)
    press('Damage')
    tap(/^Active: Riolu/)
    endTurn()
    press('By hand')
    press('Set up from here')
    expect(has(/^Active: Riolu, 10 damage/)).toBe(1)
    // 8 of the 58 cards not seen, as on the board it came from ("weigh the chance a card is prized").
    expect(await odds(/^Boss/)).toBe('14%')
  })
})
